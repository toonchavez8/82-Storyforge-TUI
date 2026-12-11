use std::{
    fmt::Write as FmtWrite,
    fs,
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use color_eyre::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;
use serde::{Deserialize, Serialize};
use storyforge_content::{
    CreationOptionDefinition, CreationShopKind, LoadedCampaign, SceneDefinition, load_campaign,
    validate_campaign,
};

use crate::dice_tray::DiceTray;
use crate::{action::UiAction, theme::Theme, theme::ThemeId, ui};
use storyforge_core::{
    AbilityAdjustmentGrant, AbilityGenerationMethod, AbilityScores, AtomicEffect, CastingStyle,
    CharacterAggregate, CharacterChoiceKind, CharacterCreationState, CharacterOptionDefinition,
    CharacterResource, ClassMagicProfile, ClassMagicProgression, CombatAction, CombatTarget,
    ContentId, CraftingRules, CreationCatalog as CoreCreationCatalog, CreationCommand,
    CreationEvent, CreationStage, CreationStepDefinition, CreationStepKind, DiceGroup, DiceRoll,
    EquipmentSlot, FlexibleCastingAction, FlexibleCastingProfile, GameCommand, GameEngine,
    GameEvent, GameState, HostileSpellInterruptionOptions, InventoryRules, ItemCommand, ItemEvent,
    ItemInstance, ItemInstanceId, ItemQuality, ItemUseEffect, LevelUpChoiceGrant, LevelUpSelection,
    LevelUpSpellReplacement, LootRules, MagicCommand, MagicEvent, MagicRules, Money,
    PlayerCharacter, PriceModifiers, RulesetCatalog, SceneChoiceSelection, SpellCastResolution,
    SpellDefinition, SpellDeflectionOptions, SpellEffect, SpellEffectApplication, SpellPreparation,
    ability_adjustment_grants, apply_creation_events, apply_option, complete_character,
    complete_configured_character, creation_option_prerequisites_match, creation_step_is_available,
    eligible_bonus_spells, handle_creation_command_with_catalog,
    hostile_spell_interruption_options, scene_condition_matches, spell_deflection_options,
};

/// Current on-disk save schema.
const SAVE_SCHEMA_VERSION: u32 = 11;
const PREVIOUS_SAVE_SCHEMA_VERSION: u32 = 10;
const SCHEMA_NINE_SAVE_SCHEMA_VERSION: u32 = 9;
const SCHEMA_EIGHT_SAVE_SCHEMA_VERSION: u32 = 8;
const SCHEMA_SEVEN_SAVE_SCHEMA_VERSION: u32 = 7;
const SCHEMA_SIX_SAVE_SCHEMA_VERSION: u32 = 6;
const SCHEMA_FIVE_SAVE_SCHEMA_VERSION: u32 = 5;
const SCHEMA_FOUR_SAVE_SCHEMA_VERSION: u32 = 4;
const SCHEMA_THREE_SAVE_SCHEMA_VERSION: u32 = 3;
const LEGACY_SAVE_SCHEMA_VERSION: u32 = 2;
const LEGACY_VERSIONED_SAVE_SCHEMA_VERSION: u32 = 1;

/// Holds scroll offsets for each focusable text panel.
///
/// Each offset is the number of lines scrolled down from the top of the
/// wrapped content. The render path clamps these values so they never point
/// past the end of the visible text.
#[derive(Debug, Default)]
pub struct ScrollState {
    /// Scroll offset for the main narrative panel.
    pub story: u16,

    /// Scroll offset for the actions/choices panel.
    pub actions: u16,

    /// Scroll offset for the character summary panel.
    pub character: u16,

    /// Scroll offset for the quest tracker panel.
    pub quest: u16,

    /// Scroll offset for the event log panel.
    pub log: u16,
}

impl ScrollState {
    /// Returns a mutable reference to the offset that matches `focus`.
    ///
    /// `Focus::Inventory` has no scroll offset because it uses directional
    /// movement for the item grid.
    #[must_use]
    fn offset_for(&mut self, focus: Focus) -> Option<&mut u16> {
        match focus {
            Focus::Story => Some(&mut self.story),
            Focus::Actions => Some(&mut self.actions),
            Focus::Character => Some(&mut self.character),
            Focus::Quest => Some(&mut self.quest),
            Focus::Log => Some(&mut self.log),
            Focus::Inventory => None,
        }
    }
}

/// Holds every piece of visible application state.
///
/// The `App` is responsible for application-level concerns such as navigation,
/// keyboard focus, UI state, and owning the gameplay engine.
///
/// Rendering only reads from this structure, making it easy to construct an
/// `App` during tests and render snapshots without creating a real terminal.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "these flags describe independent transient TUI panels and lifecycle state"
)]
pub struct App {
    /// Set to `true` once the user has requested to exit the application.
    pub(crate) should_quit: bool,

    /// The currently visible top-level screen.
    pub(crate) screen: Screen,

    /// Which pane or section currently owns keyboard focus.
    pub(crate) focus: Focus,

    /// Index of the currently selected compact-mode tab.
    ///
    /// The value is wrapped using modulo arithmetic so it always remains within
    /// the valid tab range.
    pub(crate) selected_tab: usize,

    /// Deterministic gameplay engine.
    ///
    /// The TUI never implements game rules directly. Instead it converts user
    /// input into commands and sends them to the engine, which owns the game's
    /// authoritative state.
    pub(crate) engine: GameEngine,

    /// Active color theme used throughout the UI.
    ///
    /// Keeping the theme in the application state allows future settings
    /// screens to modify it without changing the renderer.
    pub(crate) theme: Theme,

    /// Which house palette is currently active.
    ///
    /// The full palette is recomputed from this id whenever it changes. The id
    /// is the small piece of state that is saved and compared; the RGB values
    /// live in `theme.rs`.
    pub(crate) theme_id: ThemeId,

    /// Whether the inventory sidebar is open.
    pub(crate) inventory_open: bool,

    /// Whether the full character sidebar is open on the left.
    pub(crate) character_open: bool,

    /// Index of the currently selected item in the inventory grid.
    pub(crate) inventory_selected: usize,

    /// Index of the currently selected learned recipe.
    pub(crate) crafting_selected: usize,

    /// Current runtime shop selection and transaction quantity.
    pub(crate) shop_selected: usize,
    pub(crate) shop_quantity: u32,
    pub(crate) shop_mode: ShopMode,

    /// Highlighted known spell in the spellbook screen.
    pub(crate) spellbook_selected: usize,

    /// Whether the spellbook is showing a staged cast for confirmation.
    pub(crate) spellbook_cast_pending: bool,

    /// Target selected for a staged spell cast.
    pub(crate) spellbook_cast_target: CombatTarget,

    /// Selected empty point for a duel area spell, measured from the player.
    pub(crate) spellbook_cast_area_center_feet_from_player: Option<u16>,

    /// Condition selected for a typed one-condition cure effect.
    pub(crate) spellbook_cast_condition: Option<ContentId>,

    /// Opponent-held object selected for a spell that drops one object.
    pub(crate) spellbook_cast_held_object: Option<ContentId>,

    /// Direction selected for a drop effect when the cast slot allows it.
    pub(crate) spellbook_cast_drop_direction: Option<storyforge_core::DuelObjectDirection>,

    /// Slot selected for a staged leveled spell.
    pub(crate) spellbook_cast_slot: Option<u8>,

    /// Signature Spell resource selected instead of a spell slot.
    pub(crate) spellbook_cast_free_resource: Option<ContentId>,

    /// Learned Metamagic options staged for the pending spell cast.
    pub(crate) spellbook_cast_metamagic_options: Vec<ContentId>,

    /// Fierce Spell level increase staged for the pending cast.
    pub(crate) spellbook_cast_fierce_spell_level_increase: u8,

    /// Resistant Spell defensive level increase staged for the pending cast.
    pub(crate) spellbook_cast_resistant_spell_level_increase: u8,

    /// Whether the spellbook is listing Metamagic options for the staged cast.
    pub(crate) spellbook_metamagic_selection_open: bool,

    /// Highlighted option in the spellbook's Metamagic chooser.
    pub(crate) spellbook_metamagic_cursor: usize,

    /// Flexible Casting action staged in the spellbook.
    pub(crate) flexible_casting_draft: Option<FlexibleCastingDraft>,

    /// Unsaved selections staged by the interactive level-up screen.
    pub(crate) level_up: Option<LevelUpWorkflow>,

    /// Preflight or command feedback shown by the level-up screen.
    pub(crate) level_up_message: Option<String>,

    /// Scroll offsets for panels that can contain overflowed text.
    pub(crate) scroll: ScrollState,

    /// Loaded campaign content, if available.
    ///
    /// When present, the TUI renders the active scene from this data instead
    /// of the temporary placeholder text and choices.
    pub(crate) campaign: Option<LoadedCampaign>,

    /// Campaigns discovered by the start menu before one is loaded.
    pub(crate) campaign_choices: Vec<CampaignMenuEntry>,

    /// Highlighted campaign in the start menu.
    pub(crate) campaign_selected: usize,

    /// Current page of the full-screen start menu.
    pub(crate) start_menu_page: StartMenuPage,

    /// Highlighted item on the start-menu home page.
    pub(crate) start_menu_selected: usize,

    /// In-progress character creation draft state.
    pub(crate) creation: CharacterCreationState,

    /// Cursor shared by the current creation-stage list.
    pub(crate) creation_selected: usize,

    /// Whether the selected creation option is shown in the details drawer.
    pub(crate) creation_details_open: bool,

    /// Identity field currently accepting typed input.
    pub(crate) identity_field: IdentityField,

    /// Last creation-rule rejection, rendered near the active list.
    pub(crate) creation_message: Option<String>,

    /// Pronoun choices are deliberately finite so identity entry remains a predictable selection.
    pub(crate) pronoun_selected: usize,

    /// Short narrative updates shown in the creation log panel.
    pub(crate) creation_log: Vec<String>,

    /// Finished character, available after creation confirmation.
    pub(crate) character: Option<PlayerCharacter>,

    /// Selected generated roll while assigning digital ability scores.
    pub(crate) ability_pool_selected: usize,

    /// Animated dice overlay and retained roll history.
    pub(crate) dice_tray: DiceTray,

    /// Transient route cursor used by the map screen.
    pub(crate) world_route_selected: usize,

    /// Active journal category.
    pub(crate) journal_tab: JournalTab,

    /// Pending prepared spell list for a long rest.
    pub(crate) long_rest: Option<LongRestDraft>,
}

/// One campaign available from the start menu.
#[derive(Debug, Clone)]
pub(crate) struct CampaignMenuEntry {
    /// On-disk campaign directory.
    pub(crate) path: PathBuf,
    /// Display name from the campaign manifest or directory.
    pub(crate) title: String,
    /// Ruleset profile shown before loading.
    pub(crate) ruleset: String,
    /// Validation or loading problem, if the entry cannot be started.
    pub(crate) error: Option<String>,
}

/// Launch behavior chosen from the campaign menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CampaignLaunchMode {
    /// Start from a clean creation state, ignoring an existing autosave.
    New,
    /// Resume the campaign-local autosave when one exists.
    Load,
}

/// Page currently visible in the full-screen start menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartMenuPage {
    /// `StoryForge` home menu.
    Home,
    /// Campaign picker for the selected launch mode.
    Campaigns(CampaignLaunchMode),
}

/// Versioned metadata surrounding the save payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SaveEnvelope {
    schema_version: u32,
    campaign_id: String,
    #[serde(default)]
    ruleset_id: String,
    #[serde(default)]
    ruleset_version: String,
    #[serde(default)]
    ruleset_fingerprint: String,
    #[serde(default)]
    slot: SaveSlot,
    #[serde(default)]
    content_fingerprint: String,
    payload: SavePayload,
}

/// Valid save slots for the current single-slot vertical slice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum SaveSlot {
    /// Campaign-local automatic save.
    #[default]
    Autosave,
}

/// State persisted by the current vertical slice.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavePayload {
    creation: CharacterCreationState,
    game: GameState,
    creation_log: Vec<String>,
    #[serde(default)]
    dice_log: Vec<DiceRoll>,
}

/// The unversioned envelope written by the previous Phase 1 implementation.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct LegacySaveFile {
    creation: CharacterCreationState,
    game: GameState,
    creation_log: Vec<String>,
    #[serde(default)]
    dice_log: Vec<DiceRoll>,
}

/// Result of loading a save, including recovery and migration information.
#[derive(Debug)]
struct LoadedSave {
    envelope: Option<SaveEnvelope>,
    notice: Option<String>,
    needs_rewrite: bool,
}

#[derive(Debug, Clone, Copy)]
struct SaveCompatibility<'a> {
    campaign_id: &'a str,
    content_fingerprint: &'a str,
    ruleset_id: &'a str,
    ruleset_version: &'a str,
    ruleset_fingerprint: &'a str,
    previous_srd_fingerprints: Option<&'a [PreviousSrdFingerprint]>,
    ruleset_catalog: Option<&'a RulesetCatalog>,
}

#[derive(Debug)]
struct PreviousSrdFingerprint {
    ruleset_version: &'static str,
    ruleset_fingerprint: &'static str,
    campaign_fingerprint: String,
}

/// Owned ID lists used to construct the borrowed core catalog at dispatch time.
/// Content definitions are stored as option records, so this small adapter keeps
/// the core crate independent from the content crate's presentation fields.
#[derive(Debug, Default)]
struct CreationCatalogIds {
    backgrounds: Vec<ContentId>,
    traits: Vec<ContentId>,
    casting_styles: Vec<CastingStyle>,
    study_interests: Vec<ContentId>,
    affiliations: Vec<ContentId>,
    equipment_packages: Vec<ContentId>,
    companions: Vec<ContentId>,
    wands: Vec<ContentId>,
}

impl CreationCatalogIds {
    fn as_core<'a>(&'a self, ruleset: Option<&'a RulesetCatalog>) -> CoreCreationCatalog<'a> {
        CoreCreationCatalog {
            steps: ruleset.map_or(&[], |catalog| catalog.creation_steps.as_slice()),
            categories: ruleset.map_or(&[], |catalog| catalog.creation_categories.as_slice()),
            options: ruleset.map_or(&[], |catalog| catalog.options.as_slice()),
            abilities: ruleset.map_or(&[], |catalog| catalog.abilities.as_slice()),
            features: ruleset.map_or(&[], |catalog| catalog.features.as_slice()),
            backgrounds: &self.backgrounds,
            traits: &self.traits,
            casting_styles: &self.casting_styles,
            study_interests: &self.study_interests,
            affiliations: &self.affiliations,
            equipment_packages: &self.equipment_packages,
            companions: &self.companions,
            wands: &self.wands,
        }
    }
}

/// Returns the campaign-local save path used by the current vertical slice.
fn save_path(campaign: &LoadedCampaign) -> PathBuf {
    campaign.root.join(".storyforge-save.ron")
}

fn campaign_runtime_rules(
    campaign: &LoadedCampaign,
) -> Result<(InventoryRules, RulesetCatalog, LootRules, CraftingRules)> {
    Ok((
        campaign.ruleset.inventory_rules()?,
        campaign.ruleset.catalog.clone(),
        campaign.loot_rules()?,
        campaign.crafting_rules()?,
    ))
}

fn campaign_engine(state: GameState, campaign: &LoadedCampaign) -> Result<GameEngine> {
    let (inventory_rules, ruleset_catalog, loot_rules, crafting_rules) =
        campaign_runtime_rules(campaign)?;
    let shop_locations = campaign
        .shops
        .shops
        .iter()
        .map(|shop| (shop.id.clone(), shop.location.clone()))
        .collect();
    Ok(GameEngine::new_with_crafting_rules(
        state,
        42,
        inventory_rules,
        ruleset_catalog,
        loot_rules,
        storyforge_core::MagicRules::default(),
        crafting_rules,
    )
    .with_shop_locations(shop_locations)
    .with_quest_rules(campaign.quest_rules()?))
}

pub(crate) fn initial_game_state(campaign: &LoadedCampaign) -> Result<GameState> {
    let mut state = GameState::new(campaign.manifest.entry_scene.clone());
    state.money = campaign.manifest.starting_money;
    state.inventory = storyforge_core::Inventory::new(campaign.manifest.inventory_capacity);
    state.shops.extend(
        campaign
            .runtime_shops()?
            .into_iter()
            .map(|shop| (shop.id().clone(), shop)),
    );
    Ok(state)
}

#[expect(
    clippy::too_many_lines,
    reason = "the supported legacy ruleset versions stay auditable together"
)]
fn apply_academy_market_upgrade(state: &mut GameState, campaign: &LoadedCampaign) -> Result<()> {
    if campaign.manifest.id != "academy-demo"
        || !matches!(
            campaign.ruleset.manifest.version.as_str(),
            "1.4-storyforge.22"
                | "1.4-storyforge.23"
                | "1.4-storyforge.24"
                | "1.4-storyforge.25"
                | "1.4-storyforge.26"
                | "1.4-storyforge.27"
                | "1.4-storyforge.28"
                | "1.4-storyforge.29"
                | "1.4-storyforge.30"
                | "1.4-storyforge.31"
                | "1.4-storyforge.32"
                | "1.4-storyforge.33"
                | "1.4-storyforge.34"
                | "1.4-storyforge.35"
                | "1.4-storyforge.36"
                | "1.4-storyforge.37"
                | "1.4-storyforge.38"
                | "1.4-storyforge.39"
                | "1.4-storyforge.40"
                | "1.4-storyforge.41"
                | "1.4-storyforge.42"
                | "1.4-storyforge.43"
                | "1.4-storyforge.44"
                | "1.4-storyforge.45"
                | "1.4-storyforge.46"
                | "1.4-storyforge.47"
                | "1.4-storyforge.48"
                | "1.4-storyforge.49"
                | "1.4-storyforge.50"
                | "1.4-storyforge.51"
                | "1.4-storyforge.52"
                | "1.4-storyforge.53"
                | "1.4-storyforge.54"
                | "1.4-storyforge.55"
                | "1.4-storyforge.56"
                | "1.4-storyforge.57"
                | "1.4-storyforge.58"
                | "1.4-storyforge.59"
                | "1.4-storyforge.60"
                | "1.4-storyforge.61"
                | "1.4-storyforge.62"
                | "1.4-storyforge.63"
                | "1.4-storyforge.64"
                | "1.4-storyforge.65"
                | "1.4-storyforge.66"
                | "1.4-storyforge.67"
                | "1.4-storyforge.68"
                | "1.4-storyforge.69"
                | "1.4-storyforge.70"
                | "1.4-storyforge.71"
                | "1.4-storyforge.72"
                | "1.4-storyforge.73"
                | "1.4-storyforge.74"
                | "1.4-storyforge.75"
                | "1.4-storyforge.76"
                | "1.4-storyforge.77"
                | "1.4-storyforge.78"
                | "1.4-storyforge.79"
                | "1.4-storyforge.80"
                | "1.4-storyforge.81"
                | "1.4-storyforge.82"
                | "1.4-storyforge.83"
                | "1.4-storyforge.84"
                | "1.4-storyforge.85"
                | "1.4-storyforge.86"
                | "1.4-storyforge.87"
                | "1.4-storyforge.88"
                | "1.4-storyforge.89"
                | "1.4-storyforge.90"
                | "1.4-storyforge.91"
                | "1.4-storyforge.92"
                | "1.4-storyforge.93"
                | "1.4-storyforge.94"
                | "1.4-storyforge.95"
                | "1.4-storyforge.96"
                | "1.4-storyforge.97"
                | "1.4-storyforge.98"
                | "1.4-storyforge.99"
                | "1.4-storyforge.100"
                | "1.4-storyforge.101"
                | "1.4-storyforge.102"
                | "1.4-storyforge.103"
                | "1.4-storyforge.104"
                | "1.4-storyforge.105"
                | "1.4-storyforge.106"
                | "1.4-storyforge.107"
                | "1.4-storyforge.108"
                | "1.4-storyforge.109"
                | "1.4-storyforge.110"
                | "1.4-storyforge.111"
                | "1.4-storyforge.112"
                | "1.4-storyforge.113"
                | "1.4-storyforge.114"
                | "1.4-storyforge.115"
                | "1.4-storyforge.116"
                | "1.4-storyforge.117"
                | "1.4-storyforge.118"
                | "1.4-storyforge.119"
                | "1.4-storyforge.120"
                | "1.4-storyforge.121"
                | "1.4-storyforge.122"
                | "1.4-storyforge.123"
                | "1.4-storyforge.124"
                | "1.4-storyforge.125"
                | "1.4-storyforge.126"
                | "1.4-storyforge.127"
                | "1.4-storyforge.128"
                | "1.4-storyforge.129"
                | "1.4-storyforge.130"
                | "1.4-storyforge.131"
                | "1.4-storyforge.132"
                | "1.4-storyforge.133"
                | "1.4-storyforge.134"
                | "1.4-storyforge.135"
                | "1.4-storyforge.136"
                | "1.4-storyforge.137"
                | "1.4-storyforge.138"
                | "1.4-storyforge.139"
        )
    {
        return Ok(());
    }
    let market = ContentId::new("academy.shop.lantern-apothecary")?;
    if state.shops.contains_key(&market) {
        return Ok(());
    }
    if let Some(shop) = campaign
        .runtime_shops()?
        .into_iter()
        .find(|shop| shop.id() == &market)
    {
        state.shops.insert(market, shop);
        state
            .inventory
            .ensure_capacity(campaign.manifest.inventory_capacity);
        if state.money == Money::ZERO {
            state.money = campaign.manifest.starting_money;
        }
    }
    Ok(())
}

fn apply_academy_experience_upgrade(
    state: &mut GameState,
    campaign: &LoadedCampaign,
) -> Result<()> {
    if campaign.manifest.id != "academy-demo"
        || (campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.112"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.113"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.114"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.115"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.116"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.117"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.118"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.119"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.120"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.121"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.122"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.123"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.124"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.125"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.126"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.127"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.128"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.129"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.130"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.131"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.132"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.133"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.134"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.135"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.136"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.137"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.138"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.139"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.111"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.110"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.109"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.108"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.107"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.106"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.105"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.104"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.103"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.102"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.101"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.100"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.99"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.98"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.97"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.96"
            && campaign.ruleset.manifest.version.as_str() != "1.4-storyforge.95"
            && !matches!(
            campaign.ruleset.manifest.version.as_str(),
            "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30"
                | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43" | "1.4-storyforge.44" | "1.4-storyforge.45" | "1.4-storyforge.46" | "1.4-storyforge.47" | "1.4-storyforge.48" | "1.4-storyforge.49" | "1.4-storyforge.50" | "1.4-storyforge.51" | "1.4-storyforge.52" | "1.4-storyforge.53" | "1.4-storyforge.54" | "1.4-storyforge.55" | "1.4-storyforge.56" | "1.4-storyforge.57" | "1.4-storyforge.58" | "1.4-storyforge.59" | "1.4-storyforge.60" | "1.4-storyforge.61" | "1.4-storyforge.62" | "1.4-storyforge.63" | "1.4-storyforge.64" | "1.4-storyforge.65" | "1.4-storyforge.66" | "1.4-storyforge.67" | "1.4-storyforge.68" | "1.4-storyforge.69" | "1.4-storyforge.70" | "1.4-storyforge.71" | "1.4-storyforge.72" | "1.4-storyforge.73" | "1.4-storyforge.74" | "1.4-storyforge.75" | "1.4-storyforge.76" | "1.4-storyforge.77" | "1.4-storyforge.78" | "1.4-storyforge.79" | "1.4-storyforge.80" | "1.4-storyforge.81" | "1.4-storyforge.82" | "1.4-storyforge.83" | "1.4-storyforge.84" | "1.4-storyforge.85" | "1.4-storyforge.86" | "1.4-storyforge.87" | "1.4-storyforge.88" | "1.4-storyforge.89" | "1.4-storyforge.90" | "1.4-storyforge.91" | "1.4-storyforge.92" | "1.4-storyforge.93" | "1.4-storyforge.94"
            )
        )
        || !state.scene_history.iter().any(|scene| scene.as_str() == "academy.scene.duel-victory")
        || !state.event_log.iter().any(|event| matches!(
            event, GameEvent::SceneChoiceResolved { choice_id } if choice_id == "victory-continue"
        ))
    {
        return Ok(());
    }
    let Some(previous) = state.total_experience() else {
        return Ok(());
    };
    let reward = ContentId::new("academy.xp.brass-seal")?;
    if state.claimed_experience_awards.contains(&reward) {
        return Ok(());
    }
    let catalog = &campaign.ruleset.catalog;
    let Ok(award) = catalog.experience.plan_award(&reward, previous) else {
        return Ok(());
    };
    let event = GameEvent::ExperienceAwarded(award);
    storyforge_core::apply_events_with_magic_rules(
        state,
        std::slice::from_ref(&event),
        &InventoryRules::default(),
        &LootRules::default(),
        catalog,
        &MagicRules::default(),
    );
    state.event_log.push(event);
    Ok(())
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name(".storyforge-save.ron.bak")
}

fn temp_path(path: &Path) -> PathBuf {
    path.with_file_name(".storyforge-save.ron.tmp")
}

#[expect(
    clippy::too_many_lines,
    reason = "the ordered ruleset patch pairs stay together for save-compatibility review"
)]
fn is_compatible_wands_wizards_patch(
    campaign_id: &str,
    ruleset_id: &str,
    previous_version: &str,
    current_version: &str,
) -> bool {
    ruleset_id == "storyforge.wands-wizards"
        && (matches!(
            (previous_version, current_version),
            ("1.4-storyforge.14", "1.4-storyforge.15")
                | ("1.4-storyforge.15", "1.4-storyforge.16")
                | ("1.4-storyforge.17", "1.4-storyforge.18")
                | ("1.4-storyforge.18", "1.4-storyforge.19")
                | ("1.4-storyforge.19", "1.4-storyforge.20")
                | ("1.4-storyforge.20", "1.4-storyforge.21")
                | ("1.4-storyforge.21", "1.4-storyforge.22")
                | ("1.4-storyforge.22", "1.4-storyforge.23")
                | ("1.4-storyforge.23", "1.4-storyforge.24")
                | ("1.4-storyforge.24", "1.4-storyforge.25")
                | ("1.4-storyforge.25", "1.4-storyforge.26")
                | ("1.4-storyforge.26", "1.4-storyforge.27")
                | ("1.4-storyforge.27", "1.4-storyforge.28")
                | ("1.4-storyforge.28", "1.4-storyforge.29")
                | ("1.4-storyforge.29", "1.4-storyforge.30")
                | ("1.4-storyforge.30", "1.4-storyforge.31")
                | ("1.4-storyforge.31", "1.4-storyforge.32")
                | ("1.4-storyforge.32", "1.4-storyforge.33")
                | ("1.4-storyforge.33", "1.4-storyforge.34")
                | ("1.4-storyforge.34", "1.4-storyforge.35")
                | ("1.4-storyforge.35", "1.4-storyforge.36")
                | ("1.4-storyforge.36", "1.4-storyforge.37")
                | ("1.4-storyforge.37", "1.4-storyforge.38")
                | ("1.4-storyforge.38", "1.4-storyforge.39")
                | ("1.4-storyforge.39", "1.4-storyforge.40")
                | ("1.4-storyforge.40", "1.4-storyforge.41")
                | ("1.4-storyforge.41", "1.4-storyforge.42")
                | ("1.4-storyforge.42", "1.4-storyforge.43")
                | ("1.4-storyforge.43", "1.4-storyforge.44")
                | ("1.4-storyforge.44", "1.4-storyforge.45")
                | ("1.4-storyforge.45", "1.4-storyforge.46")
                | ("1.4-storyforge.46", "1.4-storyforge.47")
                | ("1.4-storyforge.47", "1.4-storyforge.48")
                | ("1.4-storyforge.48", "1.4-storyforge.49")
                | ("1.4-storyforge.49", "1.4-storyforge.50")
                | ("1.4-storyforge.50", "1.4-storyforge.51")
                | ("1.4-storyforge.51", "1.4-storyforge.52")
                | ("1.4-storyforge.52", "1.4-storyforge.53")
                | ("1.4-storyforge.53", "1.4-storyforge.54")
                | ("1.4-storyforge.54", "1.4-storyforge.55")
                | ("1.4-storyforge.55", "1.4-storyforge.56")
                | ("1.4-storyforge.56", "1.4-storyforge.57")
                | ("1.4-storyforge.57", "1.4-storyforge.58")
                | ("1.4-storyforge.58", "1.4-storyforge.59")
                | ("1.4-storyforge.59", "1.4-storyforge.60")
                | ("1.4-storyforge.60", "1.4-storyforge.61")
                | ("1.4-storyforge.61", "1.4-storyforge.62")
                | ("1.4-storyforge.62", "1.4-storyforge.63")
                | ("1.4-storyforge.63", "1.4-storyforge.64")
                | ("1.4-storyforge.64", "1.4-storyforge.65")
                | ("1.4-storyforge.65", "1.4-storyforge.66")
                | ("1.4-storyforge.66", "1.4-storyforge.67")
                | ("1.4-storyforge.67", "1.4-storyforge.68")
        ) || (campaign_id != "academy-demo"
            && matches!(
                (previous_version, current_version),
                ("1.4-storyforge.68", "1.4-storyforge.69")
                    | ("1.4-storyforge.69", "1.4-storyforge.70")
                    | ("1.4-storyforge.70", "1.4-storyforge.71")
                    | ("1.4-storyforge.71", "1.4-storyforge.72")
                    | ("1.4-storyforge.72", "1.4-storyforge.73")
                    | ("1.4-storyforge.73", "1.4-storyforge.74")
                    | ("1.4-storyforge.74", "1.4-storyforge.75")
                    | ("1.4-storyforge.75", "1.4-storyforge.76")
                    | ("1.4-storyforge.76", "1.4-storyforge.77")
                    | ("1.4-storyforge.77", "1.4-storyforge.78")
                    | ("1.4-storyforge.78", "1.4-storyforge.79")
                    | ("1.4-storyforge.79", "1.4-storyforge.80")
                    | ("1.4-storyforge.80", "1.4-storyforge.81")
                    | ("1.4-storyforge.81", "1.4-storyforge.82")
                    | ("1.4-storyforge.82", "1.4-storyforge.83")
                    | ("1.4-storyforge.83", "1.4-storyforge.84")
                    | ("1.4-storyforge.84", "1.4-storyforge.85")
                    | ("1.4-storyforge.85", "1.4-storyforge.86")
                    | ("1.4-storyforge.86", "1.4-storyforge.87")
                    | ("1.4-storyforge.87", "1.4-storyforge.88")
                    | ("1.4-storyforge.88", "1.4-storyforge.89")
                    | ("1.4-storyforge.89", "1.4-storyforge.90")
                    | ("1.4-storyforge.90", "1.4-storyforge.91")
                    | ("1.4-storyforge.91", "1.4-storyforge.92")
                    | ("1.4-storyforge.92", "1.4-storyforge.93")
                    | ("1.4-storyforge.93", "1.4-storyforge.94")
                    | ("1.4-storyforge.94", "1.4-storyforge.95")
                    | ("1.4-storyforge.95", "1.4-storyforge.96")
                    | ("1.4-storyforge.96", "1.4-storyforge.97")
                    | ("1.4-storyforge.100", "1.4-storyforge.101")
                    | ("1.4-storyforge.101", "1.4-storyforge.102")
                    | ("1.4-storyforge.102", "1.4-storyforge.103")
                    | ("1.4-storyforge.103", "1.4-storyforge.104")
                    | ("1.4-storyforge.104", "1.4-storyforge.105")
                    | ("1.4-storyforge.105", "1.4-storyforge.106")
                    | ("1.4-storyforge.106", "1.4-storyforge.107")
                    | ("1.4-storyforge.107", "1.4-storyforge.108")
                    | ("1.4-storyforge.108", "1.4-storyforge.109")
                    | ("1.4-storyforge.109", "1.4-storyforge.110")
                    | ("1.4-storyforge.110", "1.4-storyforge.111")
                    | ("1.4-storyforge.111", "1.4-storyforge.112")
                    | ("1.4-storyforge.112", "1.4-storyforge.113")
                    | ("1.4-storyforge.113", "1.4-storyforge.114")
                    | ("1.4-storyforge.114", "1.4-storyforge.115")
                    | ("1.4-storyforge.115", "1.4-storyforge.116")
                    | ("1.4-storyforge.116", "1.4-storyforge.117")
                    | ("1.4-storyforge.117", "1.4-storyforge.118")
                    | ("1.4-storyforge.118", "1.4-storyforge.119")
                    | ("1.4-storyforge.119", "1.4-storyforge.120")
                    | ("1.4-storyforge.120", "1.4-storyforge.121")
                    | ("1.4-storyforge.121", "1.4-storyforge.122")
                | ("1.4-storyforge.122", "1.4-storyforge.123")
                    | ("1.4-storyforge.123", "1.4-storyforge.124")
                    | ("1.4-storyforge.124", "1.4-storyforge.125")
                    | ("1.4-storyforge.125", "1.4-storyforge.126")
                    | ("1.4-storyforge.126", "1.4-storyforge.127")
                    | ("1.4-storyforge.127", "1.4-storyforge.128")
                    | ("1.4-storyforge.128", "1.4-storyforge.129")
                    | ("1.4-storyforge.129", "1.4-storyforge.130")
                    | ("1.4-storyforge.130", "1.4-storyforge.131")
                    | ("1.4-storyforge.131", "1.4-storyforge.132")
                    | ("1.4-storyforge.132", "1.4-storyforge.133")
                    | ("1.4-storyforge.133", "1.4-storyforge.134")
                    | ("1.4-storyforge.134", "1.4-storyforge.135")
                    | ("1.4-storyforge.135", "1.4-storyforge.136")
                    | ("1.4-storyforge.136", "1.4-storyforge.137")
                    | ("1.4-storyforge.137", "1.4-storyforge.138")
                    | ("1.4-storyforge.138", "1.4-storyforge.139")
            ))
            // Keep saves that skipped the prior app patch readable when both
            // adjacent transitions are known to be save-compatible.
            || (campaign_id != "academy-demo"
                && previous_version == "1.4-storyforge.114"
                && matches!(
                    current_version,
                    "1.4-storyforge.116"
                        | "1.4-storyforge.117"
                        | "1.4-storyforge.118"
                        | "1.4-storyforge.119"
                        | "1.4-storyforge.120"
                        | "1.4-storyforge.121"
                        | "1.4-storyforge.122"
                        | "1.4-storyforge.123"
                        | "1.4-storyforge.124"
                        | "1.4-storyforge.125"
                        | "1.4-storyforge.126"
                        | "1.4-storyforge.127"
                        | "1.4-storyforge.128"
                        | "1.4-storyforge.129"
                        | "1.4-storyforge.130"
                        | "1.4-storyforge.131"
                        | "1.4-storyforge.132"
                        | "1.4-storyforge.133"
                        | "1.4-storyforge.134"
                        | "1.4-storyforge.135"
                        | "1.4-storyforge.136"
                        | "1.4-storyforge.137"
                        | "1.4-storyforge.138"
                        | "1.4-storyforge.139"
                ))
            || (campaign_id == "academy-demo"
                && matches!(
                    (previous_version, current_version),
                    ("1.4-storyforge.16", "1.4-storyforge.17")
                        | (
                            "1.4-storyforge.18" | "1.4-storyforge.19",
                            "1.4-storyforge.20"
                        )
                        | (
                            "1.4-storyforge.19" | "1.4-storyforge.20",
                            "1.4-storyforge.21"
                                | "1.4-storyforge.22"
                                | "1.4-storyforge.23"
                                | "1.4-storyforge.24"
                                | "1.4-storyforge.25"
                                | "1.4-storyforge.26"
                                | "1.4-storyforge.27"
                                | "1.4-storyforge.28"
                                | "1.4-storyforge.29"
                                | "1.4-storyforge.30"
                                | "1.4-storyforge.31"
                                | "1.4-storyforge.32"
                                | "1.4-storyforge.33"
                                | "1.4-storyforge.34"
                                | "1.4-storyforge.35"
                                | "1.4-storyforge.36"
                                | "1.4-storyforge.37"
                                | "1.4-storyforge.38"
                                | "1.4-storyforge.39"
                                | "1.4-storyforge.40"
                                | "1.4-storyforge.41"
                                | "1.4-storyforge.42"
                                | "1.4-storyforge.43"
                        )
                        | (
                            "1.4-storyforge.39",
                            "1.4-storyforge.40"
                                | "1.4-storyforge.41"
                                | "1.4-storyforge.42"
                                | "1.4-storyforge.43"
                        )
                        | (
                            "1.4-storyforge.40",
                            "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43"
                        )
                )))
}

fn backfill_signature_spell_resources(game: &mut GameState) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let Ok(category) = ContentId::new("ww.category.signature_spells") else {
        return false;
    };
    let selected = character
        .selections
        .get(&category)
        .cloned()
        .unwrap_or_default();
    let mut changed = false;
    for spell in selected {
        let Some(slug) = spell.as_str().strip_prefix("ww.spell.") else {
            continue;
        };
        let Ok(resource) = ContentId::new(format!("ww.resource.signature-spell-{slug}")) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(entry) =
            character.resources.entry(resource)
        {
            entry.insert(CharacterResource {
                current: 1,
                maximum: 1,
            });
            changed = true;
        }
    }
    changed
}

fn backfill_academy_rain_wraith_setup(game: &mut GameState) -> bool {
    let Some(combat) = game
        .combat
        .as_mut()
        .filter(|combat| combat.setup.encounter_id.as_str() == "academy.encounter.rain-wraith")
    else {
        return false;
    };
    let (Ok(dexterity), Ok(strength)) = (
        ContentId::new("core.ability.dexterity"),
        ContentId::new("core.ability.strength"),
    ) else {
        return false;
    };
    let mut changed = false;
    if let Some(opponent) = combat.setup.opponent.as_mut() {
        if opponent.size.is_none() {
            opponent.size = Some(storyforge_core::CreatureSize::Medium);
            changed = true;
        }
        if opponent.on_ground.is_none() {
            opponent.on_ground = Some(true);
            changed = true;
        }
    }
    if combat.setup.opponent.is_some() && combat.setup.movement.is_none() {
        combat.setup.movement = Some(storyforge_core::DuelMovement {
            retreat_limit_feet: 120,
            enemy_speed_feet: 30,
            enemy_attack_range_feet: 30,
            player_basic_range_feet: 60,
        });
        changed = true;
    }
    let modifiers = &mut combat.setup.enemy_saving_throw_modifiers;
    if let std::collections::btree_map::Entry::Vacant(entry) = modifiers.entry(dexterity) {
        entry.insert(2);
        changed = true;
    }
    if let std::collections::btree_map::Entry::Vacant(entry) = modifiers.entry(strength.clone()) {
        entry.insert(1);
        changed = true;
    }
    if let std::collections::btree_map::Entry::Vacant(entry) =
        combat.setup.enemy_ability_check_modifiers.entry(strength)
    {
        entry.insert(1);
        changed = true;
    }
    changed
}

fn update_save_ruleset_origin(
    envelope: &mut SaveEnvelope,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
    content_fingerprint: &str,
) {
    if let Some(character) = envelope.payload.game.character.as_mut() {
        if let Ok(id) = ContentId::new(ruleset_id) {
            id.clone_into(&mut character.ruleset_id);
        }
        ruleset_fingerprint.clone_into(&mut character.ruleset_fingerprint);
    }
    ruleset_version.clone_into(&mut envelope.ruleset_version);
    ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
    content_fingerprint.clone_into(&mut envelope.content_fingerprint);
}

#[cfg(test)]
fn decode_save(
    text: &str,
    campaign_id: &str,
    content_fingerprint: &str,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
) -> Result<(SaveEnvelope, bool)> {
    decode_compatible_save(
        text,
        SaveCompatibility {
            campaign_id,
            content_fingerprint,
            ruleset_id,
            ruleset_version,
            ruleset_fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: None,
        },
    )
}

fn decode_compatible_save(
    text: &str,
    compatibility: SaveCompatibility<'_>,
) -> Result<(SaveEnvelope, bool)> {
    let SaveCompatibility {
        campaign_id,
        content_fingerprint,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        ..
    } = compatibility;
    if let Ok(mut envelope) = ron::from_str::<SaveEnvelope>(text) {
        if !matches!(
            envelope.schema_version,
            SAVE_SCHEMA_VERSION
                | PREVIOUS_SAVE_SCHEMA_VERSION
                | SCHEMA_NINE_SAVE_SCHEMA_VERSION
                | SCHEMA_EIGHT_SAVE_SCHEMA_VERSION
                | SCHEMA_SEVEN_SAVE_SCHEMA_VERSION
                | SCHEMA_SIX_SAVE_SCHEMA_VERSION
                | SCHEMA_FIVE_SAVE_SCHEMA_VERSION
                | SCHEMA_FOUR_SAVE_SCHEMA_VERSION
                | SCHEMA_THREE_SAVE_SCHEMA_VERSION
                | LEGACY_SAVE_SCHEMA_VERSION
                | LEGACY_VERSIONED_SAVE_SCHEMA_VERSION
        ) {
            return Err(color_eyre::eyre::eyre!(
                "unsupported save schema {}",
                envelope.schema_version
            ));
        }
        if envelope.campaign_id != campaign_id {
            return Err(color_eyre::eyre::eyre!(
                "save belongs to campaign `{}`",
                envelope.campaign_id
            ));
        }
        if envelope.schema_version == LEGACY_VERSIONED_SAVE_SCHEMA_VERSION {
            envelope.schema_version = SAVE_SCHEMA_VERSION;
            ruleset_id.clone_into(&mut envelope.ruleset_id);
            ruleset_version.clone_into(&mut envelope.ruleset_version);
            ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
            content_fingerprint.clone_into(&mut envelope.content_fingerprint);
            return Ok((envelope, true));
        }
        let mut migrated = envelope.schema_version < SAVE_SCHEMA_VERSION;
        if migrated {
            // Older schemas default inventory, attunement, currency, shops,
            // loot claims, and known recipes. Rest events without recovery
            // snapshots keep their earlier HP-only behavior. Preserve matching
            // fingerprints.
            envelope.schema_version = SAVE_SCHEMA_VERSION;
        }
        if envelope.ruleset_id.is_empty() {
            ruleset_id.clone_into(&mut envelope.ruleset_id);
            migrated = true;
        }
        if envelope.ruleset_version.is_empty() {
            ruleset_version.clone_into(&mut envelope.ruleset_version);
            migrated = true;
        }
        if envelope.ruleset_fingerprint.is_empty() {
            ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
            migrated = true;
        }
        if envelope.ruleset_id != ruleset_id {
            return Err(color_eyre::eyre::eyre!(
                "save belongs to ruleset `{}`",
                envelope.ruleset_id
            ));
        }
        migrated |= migrate_published_save_if_needed(&mut envelope, compatibility);
        if envelope.ruleset_fingerprint != ruleset_fingerprint {
            return Err(color_eyre::eyre::eyre!(
                "save ruleset fingerprint does not match the loaded ruleset"
            ));
        }
        if envelope.content_fingerprint.is_empty() {
            content_fingerprint.clone_into(&mut envelope.content_fingerprint);
            migrated = true;
        }
        if envelope.content_fingerprint != content_fingerprint {
            return Err(color_eyre::eyre::eyre!(
                "save content fingerprint does not match the loaded campaign"
            ));
        }
        if migrated
            && backfill_signature_spell_resources(&mut envelope.payload.game)
            && let Some(character) = envelope.payload.game.character.as_mut()
        {
            ruleset_fingerprint.clone_into(&mut character.ruleset_fingerprint);
        }
        return Ok((envelope, migrated));
    }

    decode_unversioned_legacy_save(
        text,
        campaign_id,
        content_fingerprint,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
    )
}

fn decode_unversioned_legacy_save(
    text: &str,
    campaign_id: &str,
    content_fingerprint: &str,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
) -> Result<(SaveEnvelope, bool)> {
    let legacy = ron::from_str::<LegacySaveFile>(text)?;
    Ok((
        SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            campaign_id: campaign_id.to_owned(),
            ruleset_id: ruleset_id.to_owned(),
            ruleset_version: ruleset_version.to_owned(),
            ruleset_fingerprint: ruleset_fingerprint.to_owned(),
            slot: SaveSlot::Autosave,
            content_fingerprint: content_fingerprint.to_owned(),
            payload: SavePayload {
                creation: legacy.creation,
                game: legacy.game,
                creation_log: legacy.creation_log,
                dice_log: legacy.dice_log,
            },
        },
        true,
    ))
}

fn migrate_published_save_if_needed(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    let SaveCompatibility {
        campaign_id,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        content_fingerprint,
        previous_srd_fingerprints,
        ruleset_catalog,
    } = compatibility;
    let previous_ruleset_version = &envelope.ruleset_version;
    let academy_upgrade = campaign_id == "academy-demo"
        && ruleset_id == "storyforge.wands-wizards"
        && is_compatible_academy_release(envelope, previous_ruleset_version, ruleset_version);
    let wands_upgrade = academy_upgrade
        || is_compatible_wands_wizards_patch(
            campaign_id,
            ruleset_id,
            previous_ruleset_version,
            ruleset_version,
        );
    let srd_upgrade = previous_srd_fingerprints.is_some_and(|predecessors| {
        predecessors.iter().any(|previous| {
            previous_ruleset_version == previous.ruleset_version
                && envelope.ruleset_fingerprint == previous.ruleset_fingerprint
                && envelope.content_fingerprint == previous.campaign_fingerprint
        })
    });
    if !wands_upgrade && !srd_upgrade {
        return false;
    }
    if wands_upgrade {
        backfill_signature_spell_resources(&mut envelope.payload.game);
        if let Some(catalog) = ruleset_catalog {
            backfill_school_bonus_spells(&mut envelope.payload.game, catalog);
            backfill_class_feature_grants(&mut envelope.payload.game, catalog);
        }
    }
    if academy_upgrade {
        backfill_academy_rain_wraith_setup(&mut envelope.payload.game);
    }
    update_save_ruleset_origin(
        envelope,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        content_fingerprint,
    );
    true
}

fn backfill_class_feature_grants(game: &mut GameState, catalog: &RulesetCatalog) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let mut changed = false;
    for class in &character.classes {
        let Some(profile) = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)
        else {
            continue;
        };
        for feature in profile
            .class_progression
            .iter()
            .filter(|row| row.class_level <= class.level)
            .flat_map(|row| &row.feature_grants)
        {
            if character.features.insert(feature.clone()) {
                character
                    .provenance
                    .entry(feature.as_str().to_owned())
                    .or_default()
                    .push(class.class_id.clone());
                changed = true;
            }
        }
    }
    changed
}

fn backfill_school_bonus_spells(game: &mut GameState, catalog: &RulesetCatalog) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let grants = eligible_bonus_spells(character, catalog);
    let mut added = Vec::new();
    for (_, spell) in grants {
        if !character.spellcasting.known_spells.contains(&spell) {
            character.spellcasting.known_spells.push(spell.clone());
            character.spellcasting.bonus_spells.push(spell.clone());
            added.push(spell);
        }
    }
    if let Some(legacy) = game.player_character.as_mut() {
        for spell in &added {
            if !legacy.spellcasting.known_spells.contains(spell) {
                legacy.spellcasting.known_spells.push(spell.clone());
            }
        }
    }
    !added.is_empty()
}

#[expect(
    clippy::too_many_lines,
    reason = "the exact prior fingerprints are kept together so save upgrades remain auditable"
)]
fn is_compatible_academy_release(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version == "1.4-storyforge.139" {
        if previous_version == "1.4-storyforge.138" {
            return envelope.ruleset_fingerprint
                == "af00eb8cb3f189b6871594ed8a010144fa8fe65a99b65ce6a9c27d40f24f2b52"
                && envelope.content_fingerprint
                    == "712e22c1a8c8fc9361a2914b4f1744901dc6c090f130935d87887cf4228606d5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.138");
    }
    if current_version == "1.4-storyforge.138" {
        if previous_version == "1.4-storyforge.137" {
            return envelope.ruleset_fingerprint
                == "621df74abf2c5e455b179b2ce9e450eb01c8d7e994f08de71a9117564e9be118"
                && envelope.content_fingerprint
                    == "1eee975ea6847fb4ae932a2affda18f4752adc7b4223997fa8167b273798224d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.137");
    }
    if current_version == "1.4-storyforge.137" {
        if previous_version == "1.4-storyforge.136" {
            return envelope.ruleset_fingerprint
                == "8a8b47b9d75171ce6141a54777b26eb4d52fb26d7b264912ee92331618349562"
                && envelope.content_fingerprint
                    == "0f4d0ada6b49e5d607c6879a19c602999178cc452068fa8247c90b37d862bb4c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.136");
    }
    if current_version == "1.4-storyforge.125" {
        if previous_version == "1.4-storyforge.124" {
            return envelope.ruleset_fingerprint
                == "1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e"
                && envelope.content_fingerprint
                    == "ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.124");
    }
    if current_version == "1.4-storyforge.136" {
        if previous_version == "1.4-storyforge.135" {
            return envelope.ruleset_fingerprint
                == "fa52bc21d2250da17912a9167af27f84dd1490cb64bb29697fb723a1d322c7e4"
                && envelope.content_fingerprint
                    == "ad52409f40a3c8209d061e7c4aaad4908163facdd3230b4d558caedb2cc62080";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.135");
    }
    if current_version == "1.4-storyforge.135" {
        if previous_version == "1.4-storyforge.134" {
            return envelope.ruleset_fingerprint
                == "b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514"
                && envelope.content_fingerprint
                    == "ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.134");
    }
    if current_version == "1.4-storyforge.134" {
        if previous_version == "1.4-storyforge.133" {
            return envelope.ruleset_fingerprint
                == "02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756"
                && envelope.content_fingerprint
                    == "583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.133");
    }
    if current_version == "1.4-storyforge.133" {
        if previous_version == "1.4-storyforge.132" {
            return envelope.ruleset_fingerprint
                == "6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1"
                && envelope.content_fingerprint
                    == "47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.132");
    }
    if current_version == "1.4-storyforge.132" {
        if previous_version == "1.4-storyforge.131" {
            return envelope.ruleset_fingerprint
                == "95d00eadcc6c5d18040d6bb92dee8a17b9cc137223637551819449d14d57a8a9"
                && envelope.content_fingerprint
                    == "a7918be3bdb1d2245250d4b258822a7cb3df3907da73889cd2457ea07df7c339";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.131");
    }
    if current_version == "1.4-storyforge.131" {
        if previous_version == "1.4-storyforge.130" {
            return envelope.ruleset_fingerprint
                == "46b8dc826ac8fb8964abfc8547b772abffe42043bc07c9151a89e1654b0c8361"
                && envelope.content_fingerprint
                    == "89e73cf5f7b4324a4a55463eb62e909144fb7e941fac8113998d4281befe739a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.130");
    }
    if current_version == "1.4-storyforge.130" {
        if previous_version == "1.4-storyforge.129" {
            return envelope.ruleset_fingerprint
                == "b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace"
                && envelope.content_fingerprint
                    == "bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.129");
    }
    if current_version == "1.4-storyforge.129" {
        if previous_version == "1.4-storyforge.128" {
            return envelope.ruleset_fingerprint
                == "1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024"
                && envelope.content_fingerprint
                    == "dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.128");
    }
    if current_version == "1.4-storyforge.128" {
        if previous_version == "1.4-storyforge.127" {
            return envelope.ruleset_fingerprint
                == "925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a"
                && envelope.content_fingerprint
                    == "c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.127");
    }
    if current_version == "1.4-storyforge.127" {
        if previous_version == "1.4-storyforge.126" {
            return envelope.ruleset_fingerprint
                == "6e21e4f6505c0881fe1315e1f61a42e5d6cb8a4a278d470e446de87bba137e89"
                && envelope.content_fingerprint
                    == "3032a643da425404f7a0411780ae082a516b0f65bf30b3df34f0c016fef38039";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.126");
    }
    if current_version == "1.4-storyforge.126" {
        if previous_version == "1.4-storyforge.125" {
            return envelope.ruleset_fingerprint
                == "adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52"
                && envelope.content_fingerprint
                    == "c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.125");
    }
    if current_version == "1.4-storyforge.125" {
        if previous_version == "1.4-storyforge.124" {
            return envelope.ruleset_fingerprint
                == "1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e"
                && envelope.content_fingerprint
                    == "ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.124");
    }
    if current_version == "1.4-storyforge.124" {
        if previous_version == "1.4-storyforge.123" {
            return envelope.ruleset_fingerprint
                == "1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13"
                && envelope.content_fingerprint
                    == "26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.123");
    }
    if current_version == "1.4-storyforge.123" {
        if previous_version == "1.4-storyforge.122" {
            return envelope.ruleset_fingerprint
                == "9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56"
                && envelope.content_fingerprint
                    == "34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.122");
    }
    if current_version == "1.4-storyforge.122" {
        if previous_version == "1.4-storyforge.121" {
            return envelope.ruleset_fingerprint
                == "9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56"
                && envelope.content_fingerprint
                    == "34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.121");
    }
    if current_version == "1.4-storyforge.121" {
        if previous_version == "1.4-storyforge.120" {
            return envelope.ruleset_fingerprint
                == "f1001d7afca80a4d1359791e539d495487f9c499ff9780ddefa975629d788255"
                && envelope.content_fingerprint
                    == "afe03869f0edfedaeb0b2d4b1de94174d936955d56e6d5b5e867e6af77f44200";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.120");
    }
    if current_version == "1.4-storyforge.120" {
        if previous_version == "1.4-storyforge.119" {
            return envelope.ruleset_fingerprint
                == "5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e"
                && envelope.content_fingerprint
                    == "54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.119");
    }
    if current_version == "1.4-storyforge.119" {
        if previous_version == "1.4-storyforge.118" {
            return envelope.ruleset_fingerprint
                == "c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1"
                && envelope.content_fingerprint
                    == "9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.118");
    }
    if current_version == "1.4-storyforge.118" {
        if previous_version == "1.4-storyforge.117" {
            return envelope.ruleset_fingerprint
                == "4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd"
                && envelope.content_fingerprint
                    == "5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.117");
    }
    if current_version == "1.4-storyforge.117" {
        if previous_version == "1.4-storyforge.116" {
            return envelope.ruleset_fingerprint
                == "d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793"
                && envelope.content_fingerprint
                    == "b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.116");
    }
    if current_version == "1.4-storyforge.116" {
        if previous_version == "1.4-storyforge.115" {
            return envelope.ruleset_fingerprint
                == "faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed"
                && envelope.content_fingerprint
                    == "40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.115");
    }
    if current_version == "1.4-storyforge.115" {
        if previous_version == "1.4-storyforge.114" {
            return envelope.ruleset_fingerprint
                == "51b9db01e16458a1fb899d8cd5956d1f6f669ccef8e35ae8ab14fb15aeabbff6"
                && envelope.content_fingerprint
                    == "6a12e397ef303d56c8d9676807bf3300e711e4c927dc61ab4992dbf60692461f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.114");
    }
    if current_version == "1.4-storyforge.114" {
        if previous_version == "1.4-storyforge.113" {
            return envelope.ruleset_fingerprint
                == "ffa847a223c87c2577eda7dbac56f4808b58303ef97b4fe60ab72548d6d8c1ba"
                && envelope.content_fingerprint
                    == "3aee006aa8ed55e599bf91b7db24774598f30697857de778dfded35cd121b8c2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.113");
    }
    if current_version == "1.4-storyforge.113" {
        if previous_version == "1.4-storyforge.112" {
            return envelope.ruleset_fingerprint
                == "6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb"
                && envelope.content_fingerprint
                    == "57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.112");
    }
    if current_version == "1.4-storyforge.112" {
        if previous_version == "1.4-storyforge.111" {
            return envelope.ruleset_fingerprint
                == "5c4b5b9b806f1a1240044dfc75ce79618052976ae8f3fc95e7606b66e6a29ce3"
                && envelope.content_fingerprint
                    == "9dc19a419ebdc7f863c702603ccda7227de4c95cac57f997737988dc77ddf584";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.111");
    }
    if current_version == "1.4-storyforge.111" {
        if previous_version == "1.4-storyforge.110" {
            return envelope.ruleset_fingerprint
                == "f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9"
                && envelope.content_fingerprint
                    == "82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.110");
    }
    if current_version == "1.4-storyforge.110" {
        if previous_version == "1.4-storyforge.109" {
            return envelope.ruleset_fingerprint
                == "3f53f4b0cd0e3aa64bae77bcb2a90c450a6dd6d56279043ddcbd7a88ff4fe31c"
                && envelope.content_fingerprint
                    == "c4bb13169234097b6d3430a0d42bdc48eb936525f22a134c774b590165acc25b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.109");
    }
    if current_version == "1.4-storyforge.109" {
        if previous_version == "1.4-storyforge.108" {
            return envelope.ruleset_fingerprint
                == "5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97"
                && envelope.content_fingerprint
                    == "bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.108");
    }
    if current_version == "1.4-storyforge.108" {
        if previous_version == "1.4-storyforge.107" {
            return envelope.ruleset_fingerprint
                == "d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d"
                && envelope.content_fingerprint
                    == "5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.107");
    }
    if current_version == "1.4-storyforge.107" {
        if previous_version == "1.4-storyforge.106" {
            return envelope.ruleset_fingerprint
                == "8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9"
                && envelope.content_fingerprint
                    == "da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.106");
    }
    if current_version == "1.4-storyforge.106" {
        if previous_version == "1.4-storyforge.105" {
            return envelope.ruleset_fingerprint
                == "9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a"
                && envelope.content_fingerprint
                    == "352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.105");
    }
    if current_version == "1.4-storyforge.105" {
        if previous_version == "1.4-storyforge.104" {
            return envelope.ruleset_fingerprint
                == "088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc"
                && envelope.content_fingerprint
                    == "f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.104");
    }
    if current_version == "1.4-storyforge.104" {
        if previous_version == "1.4-storyforge.103" {
            return envelope.ruleset_fingerprint
                == "c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df"
                && envelope.content_fingerprint
                    == "dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.103");
    }
    if current_version == "1.4-storyforge.103" {
        if previous_version == "1.4-storyforge.102" {
            return envelope.ruleset_fingerprint
                == "99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9"
                && envelope.content_fingerprint
                    == "5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.102");
    }
    if current_version == "1.4-storyforge.102" {
        if previous_version == "1.4-storyforge.101" {
            return envelope.ruleset_fingerprint
                == "851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19"
                && envelope.content_fingerprint
                    == "d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.101");
    }
    if current_version == "1.4-storyforge.101" {
        if previous_version == "1.4-storyforge.100" {
            return envelope.ruleset_fingerprint
                == "e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339"
                && envelope.content_fingerprint
                    == "f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.100");
    }
    if current_version == "1.4-storyforge.100" {
        if previous_version == "1.4-storyforge.99" {
            return envelope.ruleset_fingerprint
                == "56f58aa6b1e9c62ad213b515254c39daf4901d70dfa80479bf75a77374f57301"
                && envelope.content_fingerprint
                    == "4b1a64cc3eed6d82d4acdc552242eebcb0cd5e1ae8c8edbd69ccf53de7dd9ea7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.99");
    }
    if current_version == "1.4-storyforge.99" {
        if previous_version == "1.4-storyforge.98" {
            return envelope.ruleset_fingerprint
                == "6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d"
                && envelope.content_fingerprint
                    == "c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.98");
    }
    if current_version == "1.4-storyforge.98" {
        if previous_version == "1.4-storyforge.97" {
            return envelope.ruleset_fingerprint
                == "a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28"
                && envelope.content_fingerprint
                    == "cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.97");
    }
    if current_version == "1.4-storyforge.97" {
        if previous_version == "1.4-storyforge.96" {
            return envelope.ruleset_fingerprint
                == "6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94"
                && envelope.content_fingerprint
                    == "7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.96");
    }
    if current_version == "1.4-storyforge.96" {
        if previous_version == "1.4-storyforge.95" {
            return envelope.ruleset_fingerprint
                == "d3f1880dac36be0f3633b089eb5acf06a24a830e20222943c1a195ba3aa923ff"
                && envelope.content_fingerprint
                    == "bbda273cad60dc1e855accac894310a3e0d0ca15d4ca3d9c6a65b6cb50496985";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.95");
    }
    if current_version == "1.4-storyforge.95" {
        if previous_version == "1.4-storyforge.94" {
            return envelope.ruleset_fingerprint
                == "b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807"
                && envelope.content_fingerprint
                    == "357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.94");
    }
    if current_version == "1.4-storyforge.94" {
        if previous_version == "1.4-storyforge.93" {
            return envelope.ruleset_fingerprint
                == "17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0"
                && envelope.content_fingerprint
                    == "79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.93");
    }
    if current_version == "1.4-storyforge.93" {
        if previous_version == "1.4-storyforge.92" {
            return envelope.ruleset_fingerprint
                == "c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f"
                && envelope.content_fingerprint
                    == "bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.92");
    }
    if current_version == "1.4-storyforge.92" {
        if previous_version == "1.4-storyforge.91" {
            return envelope.ruleset_fingerprint
                == "09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732"
                && envelope.content_fingerprint
                    == "974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.91");
    }
    if current_version == "1.4-storyforge.91" {
        if previous_version == "1.4-storyforge.90" {
            return envelope.ruleset_fingerprint
                == "c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326"
                && envelope.content_fingerprint
                    == "628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.90");
    }
    if current_version == "1.4-storyforge.90" {
        if previous_version == "1.4-storyforge.89" {
            return envelope.ruleset_fingerprint
                == "708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9"
                && envelope.content_fingerprint
                    == "9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.89");
    }
    if current_version == "1.4-storyforge.88" {
        if previous_version == "1.4-storyforge.87" {
            return envelope.ruleset_fingerprint
                == "dcb576f7ccd6e27c499059fb9c83434bb14db0138c4635c00fb3824c8c106671"
                && envelope.content_fingerprint
                    == "cfe250a73eb3704adb59ce5be5e7344ff61cbabe9a088eeb4bcab9f14f288eb8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.87");
    }
    if current_version == "1.4-storyforge.89" {
        if previous_version == "1.4-storyforge.88" {
            return envelope.ruleset_fingerprint
                == "d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a"
                && envelope.content_fingerprint
                    == "af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.88");
    }
    if current_version == "1.4-storyforge.85" {
        if previous_version == "1.4-storyforge.84" {
            return envelope.ruleset_fingerprint
                == "da3760e734f25807a6dad2bc2a56c1849786ee8e65d7dfa3d61dc320fa9eaa32"
                && envelope.content_fingerprint
                    == "12ff286b6ac265d2c4ad4f2ef584de472b40d4b00c540dcb0df39004e34ce978";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.84");
    }
    if current_version == "1.4-storyforge.87" {
        if previous_version == "1.4-storyforge.86" {
            return envelope.ruleset_fingerprint
                == "367b708b89673ff652b626b389cee6d6f40e5fc4239daffc3985824a727d5159"
                && envelope.content_fingerprint
                    == "6d006d76935af06980f55b257a059058e1709fc6c934c090e30c9ac3a3307d5c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.86");
    }
    if current_version == "1.4-storyforge.86" {
        if previous_version == "1.4-storyforge.85" {
            return envelope.ruleset_fingerprint
                == "40a7630fbbd1d17e729b410c1a413ba396932b950e7e0f9c803809266be112"
                && envelope.content_fingerprint
                    == "d1c27815cac515efd200e4974d797e48d8fa9f407067f536ca043abde8ae0c93";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.85");
    }
    if current_version == "1.4-storyforge.84" {
        if previous_version == "1.4-storyforge.83" {
            return envelope.ruleset_fingerprint
                == "a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d"
                && envelope.content_fingerprint
                    == "3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.83");
    }
    if current_version == "1.4-storyforge.83" {
        if previous_version == "1.4-storyforge.82" {
            return envelope.ruleset_fingerprint
                == "aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f"
                && envelope.content_fingerprint
                    == "c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.82");
    }
    if current_version == "1.4-storyforge.82" {
        if previous_version == "1.4-storyforge.81" {
            return envelope.ruleset_fingerprint
                == "7e3adfda55f41a64478539f566d5048c307ec50ce78b39fc9019ebd6643f677e"
                && envelope.content_fingerprint
                    == "6425a0c0c84c6fef968f107184f41287d956044adb3fe313c7f6ae2d51bb8b99";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.81");
    }
    if current_version == "1.4-storyforge.81" {
        if previous_version == "1.4-storyforge.80" {
            return envelope.ruleset_fingerprint
                == "e45bd92b1ae25d25687f5fffd66aacac66798343a0d964fd4785457d27f1f283"
                && envelope.content_fingerprint
                    == "6564ed3b6856486719ccf29f5b1ae015b8ef5fd8b87e90559a500f31977362f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.80");
    }
    if current_version == "1.4-storyforge.80" {
        if previous_version == "1.4-storyforge.79" {
            return envelope.ruleset_fingerprint
                == "4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51"
                && envelope.content_fingerprint
                    == "d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.79");
    }
    if current_version == "1.4-storyforge.79" {
        if previous_version == "1.4-storyforge.78" {
            return envelope.ruleset_fingerprint
                == "7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b"
                && envelope.content_fingerprint
                    == "14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.78");
    }
    if current_version == "1.4-storyforge.78" {
        if previous_version == "1.4-storyforge.77" {
            return envelope.ruleset_fingerprint
                == "9efd18c97c0963982c09730cf42bbb3272d9ed925b89ef7d56120bac757c8162"
                && envelope.content_fingerprint
                    == "7b62f2666e8444720582ec06c894ef6dc173424f3cdfdb0d40ee7712816d98c7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.77");
    }
    if current_version == "1.4-storyforge.77" {
        if previous_version == "1.4-storyforge.76" {
            return envelope.ruleset_fingerprint
                == "ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929"
                && envelope.content_fingerprint
                    == "c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.76");
    }
    if current_version == "1.4-storyforge.76" {
        if previous_version == "1.4-storyforge.75" {
            return envelope.ruleset_fingerprint
                == "f61bd429865ef3191c98b045a8ff6b58d4316e30b8434c6857d7eba3b30c77c6"
                && envelope.content_fingerprint
                    == "f0a0e808e302bb55ca5afc88627aa225adbe1952da7c53411bf1656a3d5e1932";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.75");
    }
    if current_version == "1.4-storyforge.75" {
        if previous_version == "1.4-storyforge.74" {
            let ruleset_matches = envelope.ruleset_fingerprint
                == "4f1d330cfc9dba535b6ef8ebd460ce87ec8c556d7b00b953aa667e2aafa1e36a";
            let content_matches = envelope.content_fingerprint
                == "6855257b765c58e8bc808d984dd3db91c0fecfdd281e21f950cb2eac747f14fe";
            return ruleset_matches && content_matches;
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.74");
    }
    if current_version == "1.4-storyforge.74" {
        if previous_version == "1.4-storyforge.73" {
            return envelope.ruleset_fingerprint
                == "b881f19f85a84f32619c53f0d949bc9a9259b839a42c4f335dec3f407c3f435a"
                && envelope.content_fingerprint
                    == "b7bc31f39b3f873973a9702a2e06d4c5fd797c19d72c226f3ab91bca0a041af8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.73");
    }
    if current_version == "1.4-storyforge.73" {
        if previous_version == "1.4-storyforge.72" {
            return envelope.ruleset_fingerprint
                == "45e561dbdeb07754c9d2bdac4b02d5ed8f88424f82d3e68f63402a4be7979e58"
                && envelope.content_fingerprint
                    == "10e8d0761f860187b5a06d852b41cf64e8a0be09196ddf53b5cd7c3976d5dd7b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.72");
    }
    if current_version == "1.4-storyforge.72" {
        if previous_version == "1.4-storyforge.71" {
            return envelope.ruleset_fingerprint
                == "c5efbdfeb356f3b8c6d6403d0ca3919ecb2fcf369107cd5ad4aee72b480157a0"
                && envelope.content_fingerprint
                    == "5bae3abbffb739b27558a7c84c37eb9feb37ceb2ffeb3751b89af6370f3ba42a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.71");
    }
    if current_version == "1.4-storyforge.71" {
        if previous_version == "1.4-storyforge.70" {
            return envelope.ruleset_fingerprint
                == "deb37293a43ace3831f9af4dd1d73b96bf1d46d7452732bb3651806498c7a7f9"
                && envelope.content_fingerprint
                    == "88e6deb70d8cf7031e0bb7e99ec342013588defd547857d414b4d4aef9194a2d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.70");
    }
    if current_version == "1.4-storyforge.70" {
        if previous_version == "1.4-storyforge.69" {
            return envelope.ruleset_fingerprint
                == "f9c104039d9b80b78797a518f4aef62674c1c7d27a1ef09284e845a6f5118d83"
                && envelope.content_fingerprint
                    == "8af6e130ce74f92f9f75289ab7113804044af118e445691b1e176c7ff14ca5b0";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.69");
    }
    if current_version == "1.4-storyforge.69" {
        if previous_version == "1.4-storyforge.68" {
            return envelope.ruleset_fingerprint
                == "7b8b4c627e773b1d372a9773f9fa1feded9c250b1e1562cbeb190a74bc8740fe"
                && envelope.content_fingerprint
                    == "6c1c3abcf7c09094abaa197eaf6f17d26f0264d471ce4ca0f359217e34cee17a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.68");
    }
    if current_version == "1.4-storyforge.68" {
        if previous_version == "1.4-storyforge.67" {
            return envelope.ruleset_fingerprint
                == "9475594ec4ef7069ef49eacea41d8d6500a357ccf83cf97c025bf07f8808fe9c"
                && envelope.content_fingerprint
                    == "50137964d0a8bd3bdee7a019221c5b48e131bde58199a7495e90d234f9d26358";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.67");
    }
    if current_version == "1.4-storyforge.67" {
        if previous_version == "1.4-storyforge.66" {
            return envelope.ruleset_fingerprint
                == "ba24e888f582d09e01708e36bfe9f23221927eafb7f4291b54b456658b2fc011"
                && envelope.content_fingerprint
                    == "79f3d61b8e4efb9da7141fab9ff925cffc101486d57ea37b260c533d301e9d72";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.66");
    }
    if current_version == "1.4-storyforge.66" {
        if previous_version == "1.4-storyforge.65" {
            return envelope.ruleset_fingerprint
                == "efa71f52c07ba3f13de4be417f07099b7b1ac42345ce446cbffbabcdf8f929ec"
                && envelope.content_fingerprint
                    == "8c068a0d67f6bdb64fa0e0b2726470e99c7cc7b3d41de2691c16da9bfb3eb36a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.65");
    }
    if current_version == "1.4-storyforge.65" {
        if previous_version == "1.4-storyforge.64" {
            return envelope.ruleset_fingerprint
                == "6819f2ed3ac4e6de7d71d0a4fd43d9441486014b81c93bb7c80a4353e0515949"
                && envelope.content_fingerprint
                    == "b1bf281ebf5e4fe3cb9123613da94424cdcd68dcee82e6877628d8272a7d9da2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.64");
    }
    if current_version == "1.4-storyforge.64" {
        if previous_version == "1.4-storyforge.63" {
            return envelope.ruleset_fingerprint
                == "aa57b041f3f1c37929e9f37c649b3df5214f3ac9fcd506ac3ae366df869da38b"
                && envelope.content_fingerprint
                    == "22750a644b59e45391125dc01123748d652f5807c2a2a44d92556df536f81cf1";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.63");
    }
    if current_version == "1.4-storyforge.63" {
        if previous_version == "1.4-storyforge.62" {
            return envelope.ruleset_fingerprint
                == "025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf"
                && envelope.content_fingerprint
                    == "0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.62");
    }
    if current_version == "1.4-storyforge.62" {
        if previous_version == "1.4-storyforge.61" {
            return envelope.ruleset_fingerprint
                == "7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead"
                && envelope.content_fingerprint
                    == "63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.61");
    }
    if current_version == "1.4-storyforge.61" {
        if previous_version == "1.4-storyforge.60" {
            return envelope.ruleset_fingerprint
                == "9f456986b82e65c4ee1d0161437ce12309a8eb3fd06e187a7c6a2b8924cf6fa4"
                && envelope.content_fingerprint
                    == "9b82a196f3b1e0f9c10f658f52c394604d88265c2abec7b8b75fb36fc90f833b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.60");
    }
    if current_version == "1.4-storyforge.60" {
        if previous_version == "1.4-storyforge.59" {
            return envelope.ruleset_fingerprint
                == "89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5"
                && envelope.content_fingerprint
                    == "00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.59");
    }
    if current_version == "1.4-storyforge.59" {
        if previous_version == "1.4-storyforge.58" {
            return envelope.ruleset_fingerprint
                == "3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a"
                && envelope.content_fingerprint
                    == "4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.58");
    }
    if current_version == "1.4-storyforge.58" {
        if previous_version == "1.4-storyforge.57" {
            return envelope.ruleset_fingerprint
                == "cbb9185d64ad561f4fbdbb94d29fd4e43abecdceb3de0cd8e105899761001bab"
                && envelope.content_fingerprint
                    == "b12ef6c6a82cad8e68fbcc6c5c63c784217bdb55f0f1c65f3d93320e93582076";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.57");
    }
    if current_version == "1.4-storyforge.57" {
        if previous_version == "1.4-storyforge.56" {
            return envelope.ruleset_fingerprint
                == "3f6d4d6e8fc228678f959e4c6d8d4bb0621ddf0dad3efb3393345b0771a8e17c"
                && envelope.content_fingerprint
                    == "43e1cfd947c3621176f43fb394d992a507131681bfff9df5ac4041b60c4080c8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.56");
    }
    if current_version == "1.4-storyforge.56" {
        if previous_version == "1.4-storyforge.55" {
            return envelope.ruleset_fingerprint
                == "ddb15bb050aa79d38ff2476304365ecf080a1b4aa2e326d4817a78cd4c0369f2"
                && envelope.content_fingerprint
                    == "4ec676f73d5b08d05316518a2b554ec7341504fd0bc4c7a3088d13b630394be9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.55");
    }
    if current_version == "1.4-storyforge.55" {
        if previous_version == "1.4-storyforge.54" {
            return envelope.ruleset_fingerprint
                == "f19665e1e4dd8248bdcd271d0458a9aa8d73a13e28c4ea9dba9fdf7dd3394e66"
                && envelope.content_fingerprint
                    == "f99521d15163875b915f2f07b326610e98ba3a52373879a2b915864adc31b0c9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.54");
    }
    if current_version == "1.4-storyforge.54" {
        if previous_version == "1.4-storyforge.53" {
            return envelope.ruleset_fingerprint
                == "2554b2b82e669bca4bbf05fb932133e42933c8d0985c6639febab5d2c7bc0f05"
                && envelope.content_fingerprint
                    == "22c27e0911d2f76d8551dc58e233c3135442da93f48c9d0f148de98e745dbc95";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.53");
    }
    if current_version == "1.4-storyforge.53" {
        if previous_version == "1.4-storyforge.52" {
            return envelope.ruleset_fingerprint
                == "e57c5470087b8bb341812ef94efea97abf295a96d7ab6aad1971d4475fb2ae4c"
                && envelope.content_fingerprint
                    == "1506bf6a95f68e262a14f4e7e72e5f4291b84b09f6153511a3bafe07f4e66e75";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.52");
    }
    if current_version == "1.4-storyforge.52" {
        if previous_version == "1.4-storyforge.51" {
            return envelope.ruleset_fingerprint
                == "8bab1e27b73d02262c68dd1f3444b06becdd56352670df52da9c2918e40a7b6a"
                && envelope.content_fingerprint
                    == "d1c5178b90e7d1f59f2e302a221f888d21c1d0ab3216304608d2e76a2ddf4f5a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.51");
    }
    if current_version == "1.4-storyforge.51" {
        if previous_version == "1.4-storyforge.50" {
            return envelope.ruleset_fingerprint
                == "632faae48fe45b854998c70349b4656696f64c315233f78502877e87705f682e"
                && envelope.content_fingerprint
                    == "4e91b2463667ffab2f37b64d1671c98611044aa2354d9115fed36029463fa94f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.50");
    }
    if current_version == "1.4-storyforge.50" {
        if previous_version == "1.4-storyforge.49" {
            return envelope.ruleset_fingerprint
                == "21a0fb4ae9acbc8a2e323c88f52a48da90dcaeb1daefc1a18ee016347ecefa44"
                && envelope.content_fingerprint
                    == "cbcceef130dc65268dfa559bc90486d784272e40b2b678b7b2c107a276658e80";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.49");
    }
    if current_version == "1.4-storyforge.49" {
        if previous_version == "1.4-storyforge.48" {
            return envelope.ruleset_fingerprint
                == "c0f90d6728d60225d7ba3b7f411cdf566b401554587e52616a94c30c83e3929e"
                && envelope.content_fingerprint
                    == "7c862f80082d68f1595079332b9bd8f75225b5f52251e9c062d83e491bbaa78c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.48");
    }
    if current_version == "1.4-storyforge.48" {
        if previous_version == "1.4-storyforge.47" {
            return envelope.ruleset_fingerprint
                == "5807fc671ab51ffb7b027b5e0714b8081bff718393e92dada936b4c17e56d8cf"
                && envelope.content_fingerprint
                    == "9a4e178668596efa39cf40ea95564a1e4f6d51fd616b8f3ec8c036f66bbce6d4";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.47");
    }
    if current_version == "1.4-storyforge.47" {
        if previous_version == "1.4-storyforge.46" {
            return envelope.ruleset_fingerprint
                == "0ed9bea0443da8026662ed543d60cd56f9312be4d9f82056ee7f0a109b5b64fc"
                && envelope.content_fingerprint
                    == "cd4937ea27fb38fb0ea85a83eb9edc286193803f23adf77a211aa40fc933613a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.46");
    }
    if current_version == "1.4-storyforge.46" {
        if previous_version == "1.4-storyforge.45" {
            return envelope.ruleset_fingerprint
                == "82bf0fca076fc4f8cd64d05de7c4278d0b15e810a2a62df01199992f0312e9e1"
                && envelope.content_fingerprint
                    == "bad2043bf88f1818a5030f925e6cced44631e2e3fb3867e2164feb295d8aba1b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.45");
    }
    if current_version == "1.4-storyforge.45" {
        if previous_version == "1.4-storyforge.44" {
            return envelope.ruleset_fingerprint
                == "f64d89a95f90d28b78deb7781b44498672da1315d2be6cf6b19c83803c7c2593"
                && envelope.content_fingerprint
                    == "4b9a97e3c394441060e96c7f4ec5791db7b25171fc1c90ffeabeb00d48837940";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.44");
    }
    if current_version == "1.4-storyforge.44" {
        if previous_version == "1.4-storyforge.43" {
            return envelope.ruleset_fingerprint
                == "e0cb4cd0a832379db8e1c10fa9eb236d66a936de2f1ba5278d668cf454877e65"
                && envelope.content_fingerprint
                    == "4c7381b3e03979d366bf46355571ea51dd7ff9e8bad41c5cfeb43b4c0a7916c7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.43");
    }
    // Match published campaign and ruleset fingerprints before upgrading a save.
    match (previous_version, current_version) {
        (
            "1.4-storyforge.21",
            "1.4-storyforge.22" | "1.4-storyforge.23" | "1.4-storyforge.24" | "1.4-storyforge.25"
            | "1.4-storyforge.26" | "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29"
            | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33"
            | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "711873861d2668a9011f9b6ae6476044ba693fc64c97e9bf4e3da631e371166f"
                && envelope.content_fingerprint
                    == "7ec8b23f62cfe7fe0f942913887334f7b406a7dc69651d1b88f9ac164513e3a4"
        }
        (
            "1.4-storyforge.22",
            "1.4-storyforge.23" | "1.4-storyforge.24" | "1.4-storyforge.25" | "1.4-storyforge.26"
            | "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30"
            | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34"
            | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "fe60217dd1a0d900012f1503451a452229d6dd8c20cbdbd9c8d2a3a4b5fd1183"
                && envelope.content_fingerprint
                    == "e56f939b29163d43cc508922f847c078f8fb80c080c0838ae874192b44dcb3d0"
        }
        (
            "1.4-storyforge.23",
            "1.4-storyforge.24" | "1.4-storyforge.25" | "1.4-storyforge.26" | "1.4-storyforge.27"
            | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31"
            | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35"
            | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "69d4998751cc065818dc85ca8721c3b6b7d9df1ae4b517890ea7e3865688a504"
                && envelope.content_fingerprint
                    == "42cd7f56e88a5e3f34972fd07fffbc687e7f941671884dbcdbeadc081f5103da"
        }
        (
            "1.4-storyforge.24",
            "1.4-storyforge.25" | "1.4-storyforge.26" | "1.4-storyforge.27" | "1.4-storyforge.28"
            | "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32"
            | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36"
            | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "14117403a007541dc5323e81f2f9213f1b9e2c32a5ea8f3b3518c9832ec7687b"
                && envelope.content_fingerprint
                    == "f2c7554e6762a2ba54cbd9af0d60469148555b5d5c648b77f512e7fc49b9668b"
        }
        (
            "1.4-storyforge.25",
            "1.4-storyforge.26" | "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29"
            | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33"
            | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "13f72fb055bdf02e97bf17efc666782c6e4cd325d64ea10d2f3b305a5fc0b8e4"
                && envelope.content_fingerprint
                    == "4ef3674a1b6d295f868b5737f6980585214cc685be214b7de42feff02285a435"
        }
        (
            "1.4-storyforge.26",
            "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30"
            | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34"
            | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "c2e72ab95fab387cabee7ac1aee75db2a488386233a6873c67a005a249f37f86"
                && envelope.content_fingerprint
                    == "cfd66ad39f8aedfd99b6bca8ade1e32641ac3c1d01e57cd10ca1114144b8ba91"
        }
        (
            "1.4-storyforge.27",
            "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31"
            | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35"
            | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "9d540aa00afcba65a61b0af0ab48c7885279cf0be099716e3c45d1967f8128a7"
                && envelope.content_fingerprint
                    == "75c49a3c4517719a023009c19e7b8c9285ac4446aa94f1d164ca6815fce5374c"
        }
        (
            "1.4-storyforge.28",
            "1.4-storyforge.29" | "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32"
            | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36"
            | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "4903c07b3dc49bb38abc1152e094a7e99efd7f46b5dfd98ab948c4497e3b9732"
                && envelope.content_fingerprint
                    == "0829fb68182d2e4f3e687b62bb61c8241c6232f92a5c331635b650ceb7f633a0"
        }
        (
            "1.4-storyforge.29",
            "1.4-storyforge.30" | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33"
            | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "8fe60c913d5e6eb5ba06f73d05ac916989a5a56f077baed3bfc30301fe8fb871"
                && envelope.content_fingerprint
                    == "9abad1c283c74acd6b235f1a9de5d1e5b8457a24159ac292a768c18689af0b10"
        }
        (
            "1.4-storyforge.30",
            "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34"
            | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "81748828f3838d9e59419915dccc20c6bfba2d479dfebbbfcd873aacdc05346e"
                && envelope.content_fingerprint
                    == "0b2ba797bc84bd930708d4b1fc0b396fc0e54077a35c202347ea46967b4160bb"
        }
        (
            "1.4-storyforge.31",
            "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35"
            | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "1354712a15e4975769e48db025e2283328cd70443d087d280283081cdcbb38e9"
                && envelope.content_fingerprint
                    == "8d20c7e6ee0d0ae74d6a9ae810f51530fac1b140fbbcbcca08e46146c9725cb1"
        }
        (
            "1.4-storyforge.32",
            "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36"
            | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "ff50808dec20469facad01dd33723ee3bf93f0b7b5ebf50030f623c510cb75de"
                && envelope.content_fingerprint
                    == "b341622698b0914b13f8dad4be906d79814ada61647cd19d1d7bd7a416691f85"
        }
        (
            "1.4-storyforge.33",
            "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37"
            | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "52efbb421bb194125af836e49a46b47f4bf4665fabd3d4c0d2fdbbd1adb0f88d"
                && envelope.content_fingerprint
                    == "6711243af12d30794dc7b769b8b1b371bec95da18f3781facc5d9679db88e15e"
        }
        (
            "1.4-storyforge.34",
            "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38"
            | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        )
        | (
            "1.4-storyforge.35",
            "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39"
            | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "d9700e3f6711a90c0ec250307fcee1f3c0501f32f18726d003f8067d4e3b2ab7"
                && envelope.content_fingerprint
                    == "00b39500c4aa77c71cd174a372ebf4ce2c77467e606b7dad4b33bb6b899f2506"
        }
        (
            "1.4-storyforge.36",
            "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40"
            | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "f1ebf871b1b91995a8c23f2bb411096ccca880c38546406307d3390af5fe61e3"
                && envelope.content_fingerprint
                    == "23d4132b04aa7bd3ee05362dc7e9dc85b3b68ec1f59d0cc84ff2e7e36eec3a3a"
        }
        (
            "1.4-storyforge.37",
            "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41"
            | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "bfac48c6404793a289e8d6bdd3c4c46d3c8874a6c7db4af72313e84aba538b52"
                && envelope.content_fingerprint
                    == "093977f7935da559638ca8c7835563216d74303937d546f946fa1684b7dd1d8d"
        }
        (
            "1.4-storyforge.38",
            "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42"
            | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "d68706f97e15dea27a5d5e08fc3b204a27a1cec64b736e55ebf32cb903399f7a"
                && envelope.content_fingerprint
                    == "d5746881903beadb801b639007e791fff0b5caba2daa42c6a5c0f35c38d3e68c"
        }
        (
            "1.4-storyforge.39",
            "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43",
        ) => {
            envelope.ruleset_fingerprint
                == "c080cbfe4418f366276516928632971c6fc46aaa37c79c8f71db21010ea48ac2"
                && envelope.content_fingerprint
                    == "b27778eb9b12856fb14d3f22450577da8f2bc16535d587c476a3c2e582b4bf8c"
        }
        ("1.4-storyforge.40", "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43") => {
            envelope.ruleset_fingerprint
                == "f9f71e16fc547656b316a8f7f5b9de57cf569f95da5c301c3596693458fc2fd3"
                && envelope.content_fingerprint
                    == "f34af9ecfcc97df442f662f947e5895af0b4befb7d2d90cb339cc6480f4239e6"
        }
        ("1.4-storyforge.41", "1.4-storyforge.42" | "1.4-storyforge.43") => {
            envelope.ruleset_fingerprint
                == "0012299836291da88a318c01732d2f0303d72c92bbd6d0591024c2415aa5fdf8"
                && envelope.content_fingerprint
                    == "c897d4f828e051d4f442b50adf28244df8e4e73e9df0694f1c42423f6561e240"
        }
        ("1.4-storyforge.42", "1.4-storyforge.43") => {
            envelope.ruleset_fingerprint
                == "0bb4ecb203e172e5e46ea3fc306b2a628c9ca92bbd49c4393315c891214610d0"
                && envelope.content_fingerprint
                    == "4309794f36438c7ada0b4c54612e52a7edecfa6146eb622430fce3aeec365b84"
        }
        _ => false,
    }
}

#[cfg(test)]
fn read_save(
    path: &Path,
    campaign_id: &str,
    content_fingerprint: &str,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
) -> Result<(SaveEnvelope, bool)> {
    let text = fs::read_to_string(path)?;
    decode_save(
        &text,
        campaign_id,
        content_fingerprint,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
    )
}

fn recovery_path(path: &Path) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let file_name = path.file_name().map_or_else(
        || "save".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    path.with_file_name(format!("{file_name}.corrupt-{timestamp}"))
}

fn archive_save(path: &Path) -> Option<PathBuf> {
    if !path.exists() {
        return None;
    }
    let archived = recovery_path(path);
    fs::rename(path, &archived).ok().map(|()| archived)
}

/// Loads a save, migrating legacy data and recovering from a bad primary file.
fn load_save(campaign: &LoadedCampaign) -> Result<LoadedSave> {
    let mut save = load_save_from_paths(campaign)?;
    if save.needs_rewrite
        && let Some(envelope) = save.envelope.as_mut()
    {
        apply_academy_market_upgrade(&mut envelope.payload.game, campaign)?;
        apply_academy_experience_upgrade(&mut envelope.payload.game, campaign)?;
    }
    Ok(save)
}

fn previous_srd_fingerprints(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<&'static [(&'static str, &'static str)]> {
    match (
        id,
        ruleset.manifest.version.as_str(),
        ruleset.fingerprint.as_str(),
    ) {
        (
            "storyforge.dnd5e-2014-srd",
            "0.1.4",
            "9bd71871bfd166aaeb7fff960c3ee72e4fbc3917f5ba8fb2f4b0090c9162f9d1",
        ) => Some(&[
            (
                "0.1.0",
                "ad5cbaaeebe600ca7e697a74dd3dd420a8d46e3bfd1dd239c438731e9aecae6d",
            ),
            (
                "0.1.1",
                "c43317ee0bda9cbf5ee43fcd1fd681d75111687e39d272c7f2c450ab8e786571",
            ),
            (
                "0.1.2",
                "3e5ac32d1372db6b9f68f52c9bb24996765d0e3616d6d2022bc328f3a376d2ee",
            ),
            (
                "0.1.3",
                "992498e690cc2d55c0e4e6d47f796af8be134ad34d60a9e1eb14f8c4bb042bcb",
            ),
        ]),
        (
            "storyforge.dnd5e-2014-srd",
            "0.1.3",
            "992498e690cc2d55c0e4e6d47f796af8be134ad34d60a9e1eb14f8c4bb042bcb",
        ) => Some(&[
            (
                "0.1.0",
                "ad5cbaaeebe600ca7e697a74dd3dd420a8d46e3bfd1dd239c438731e9aecae6d",
            ),
            (
                "0.1.1",
                "c43317ee0bda9cbf5ee43fcd1fd681d75111687e39d272c7f2c450ab8e786571",
            ),
            (
                "0.1.2",
                "3e5ac32d1372db6b9f68f52c9bb24996765d0e3616d6d2022bc328f3a376d2ee",
            ),
        ]),
        (
            "storyforge.dnd5e-2024-srd",
            "0.1.4",
            "1bba93f42b0e602910c05f4b2aa0313e7991afb6733848063d79afb3add82f74",
        ) => Some(&[
            (
                "0.1.0",
                "c575bb555d83130f9d0e7ea64eca6e0f5c48ba5c60046080771b6c9ce553a63d",
            ),
            (
                "0.1.1",
                "0bab935828f2226c91b4efc9e23daabe4a0d16a92f165610e1dd456ef98242de",
            ),
            (
                "0.1.2",
                "6913a35bd8980468110ab5b0fa20da8e70e849c7c6c30e625e1b78578bfb0981",
            ),
            (
                "0.1.3",
                "2daba6e9e022bda99a19dfe15eef61820067dc89c1b6b5d9fd2537e1d40c22a0",
            ),
        ]),
        (
            "storyforge.dnd5e-2024-srd",
            "0.1.3",
            "2daba6e9e022bda99a19dfe15eef61820067dc89c1b6b5d9fd2537e1d40c22a0",
        ) => Some(&[
            (
                "0.1.0",
                "c575bb555d83130f9d0e7ea64eca6e0f5c48ba5c60046080771b6c9ce553a63d",
            ),
            (
                "0.1.1",
                "0bab935828f2226c91b4efc9e23daabe4a0d16a92f165610e1dd456ef98242de",
            ),
            (
                "0.1.2",
                "6913a35bd8980468110ab5b0fa20da8e70e849c7c6c30e625e1b78578bfb0981",
            ),
        ]),
        _ => None,
    }
}

fn load_save_from_paths(campaign: &LoadedCampaign) -> Result<LoadedSave> {
    let path = save_path(campaign);
    let backup = backup_path(&path);
    let ruleset_id = campaign.ruleset.manifest.id.to_string();
    let previous_srd = previous_srd_fingerprints(&ruleset_id, &campaign.ruleset)
        .unwrap_or_default()
        .iter()
        .map(
            |(ruleset_version, ruleset_fingerprint)| PreviousSrdFingerprint {
                ruleset_version,
                ruleset_fingerprint,
                campaign_fingerprint: campaign.fingerprint_with_ruleset(ruleset_fingerprint),
            },
        )
        .collect::<Vec<_>>();
    let compatibility = SaveCompatibility {
        campaign_id: &campaign.manifest.id,
        content_fingerprint: &campaign.fingerprint,
        ruleset_id: &ruleset_id,
        ruleset_version: &campaign.ruleset.manifest.version,
        ruleset_fingerprint: &campaign.ruleset.fingerprint,
        previous_srd_fingerprints: (!previous_srd.is_empty()).then_some(&previous_srd),
        ruleset_catalog: Some(&campaign.ruleset.catalog),
    };

    if path.exists()
        && let Some(incompatible) = preserve_incompatible_save(&path, &backup, compatibility)
    {
        return Ok(incompatible);
    }

    if path.exists() {
        return load_existing_primary(&path, &backup, compatibility);
    }

    if let Some(recovered) = recover_backup(&path, &backup, compatibility)? {
        return Ok(recovered);
    }

    Ok(LoadedSave {
        envelope: None,
        notice: None,
        needs_rewrite: false,
    })
}

fn load_existing_primary(
    path: &Path,
    backup: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Result<LoadedSave> {
    match read_compatible_save(path, compatibility) {
        Ok((envelope, migrated)) => Ok(LoadedSave {
            envelope: Some(envelope),
            notice: None,
            needs_rewrite: migrated,
        }),
        Err(primary_error) if backup.exists() => {
            if let Ok((envelope, _)) = read_compatible_save(backup, compatibility) {
                fs::copy(backup, path)?;
                return Ok(LoadedSave {
                    envelope: Some(envelope),
                    notice: Some(format!(
                        "Primary save was damaged; restored the backup ({primary_error})."
                    )),
                    needs_rewrite: true,
                });
            }
            if save_has_fingerprint_mismatch(backup, compatibility) {
                return Ok(LoadedSave {
                    envelope: None,
                    notice: Some(
                        "The primary save is unreadable and its backup uses different campaign or ruleset content; both files were left in place."
                            .to_owned(),
                    ),
                    needs_rewrite: false,
                });
            }
            let archived = archive_save(path);
            let _ = archive_save(backup);
            Ok(LoadedSave {
                envelope: None,
                notice: Some(format!(
                    "Save and backup were unreadable; the primary was moved to {} ({primary_error}).",
                    recovery_location(archived)
                )),
                needs_rewrite: false,
            })
        }
        Err(error) => {
            let archived = archive_save(path);
            Ok(LoadedSave {
                envelope: None,
                notice: Some(format!(
                    "Save could not be read and was moved to {} ({error}).",
                    recovery_location(archived)
                )),
                needs_rewrite: false,
            })
        }
    }
}

fn recover_backup(
    path: &Path,
    backup: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Result<Option<LoadedSave>> {
    if !backup.exists() {
        return Ok(None);
    }
    if let Ok((envelope, _)) = read_compatible_save(backup, compatibility) {
        fs::copy(backup, path)?;
        return Ok(Some(LoadedSave {
            envelope: Some(envelope),
            notice: Some("Primary save was missing; restored the backup.".to_owned()),
            needs_rewrite: true,
        }));
    }
    if save_has_fingerprint_mismatch(backup, compatibility) {
        return Ok(Some(LoadedSave {
            envelope: None,
            notice: Some(
                "The backup uses different campaign or ruleset content and was left in place. Restore matching content to resume it."
                    .to_owned(),
            ),
            needs_rewrite: false,
        }));
    }
    let _ = archive_save(backup);
    Ok(None)
}

fn read_compatible_save(
    path: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Result<(SaveEnvelope, bool)> {
    decode_compatible_save(&fs::read_to_string(path)?, compatibility)
}

fn recovery_location(archived: Option<PathBuf>) -> String {
    archived.map_or_else(
        || "recovery storage".to_owned(),
        |path| path.display().to_string(),
    )
}

fn preserve_incompatible_save(
    path: &Path,
    backup: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Option<LoadedSave> {
    if !save_has_fingerprint_mismatch(path, compatibility)
        || read_compatible_save(path, compatibility).is_ok()
    {
        return None;
    }

    if backup.exists()
        && let Ok((backup_envelope, _)) = read_compatible_save(backup, compatibility)
    {
        return Some(LoadedSave {
            envelope: Some(backup_envelope),
            notice: Some(
                "The primary save uses different campaign or ruleset content and was left in place; a matching backup was loaded."
                    .to_owned(),
            ),
            needs_rewrite: false,
        });
    }

    Some(LoadedSave {
        envelope: None,
        notice: Some(
            "The save uses different campaign or ruleset content and was left in place. Restore matching content to resume it."
                .to_owned(),
        ),
        needs_rewrite: false,
    })
}

fn save_has_fingerprint_mismatch(path: &Path, compatibility: SaveCompatibility<'_>) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(envelope) = ron::from_str::<SaveEnvelope>(&text) else {
        return false;
    };
    matches!(
        envelope.schema_version,
        SAVE_SCHEMA_VERSION
            | PREVIOUS_SAVE_SCHEMA_VERSION
            | SCHEMA_NINE_SAVE_SCHEMA_VERSION
            | SCHEMA_EIGHT_SAVE_SCHEMA_VERSION
            | SCHEMA_SEVEN_SAVE_SCHEMA_VERSION
            | SCHEMA_SIX_SAVE_SCHEMA_VERSION
            | SCHEMA_FIVE_SAVE_SCHEMA_VERSION
            | SCHEMA_FOUR_SAVE_SCHEMA_VERSION
            | SCHEMA_THREE_SAVE_SCHEMA_VERSION
            | LEGACY_SAVE_SCHEMA_VERSION
            | LEGACY_VERSIONED_SAVE_SCHEMA_VERSION
    ) && envelope.campaign_id == compatibility.campaign_id
        && (envelope.ruleset_id.is_empty() || envelope.ruleset_id == compatibility.ruleset_id)
        && ((!envelope.ruleset_fingerprint.is_empty()
            && envelope.ruleset_fingerprint != compatibility.ruleset_fingerprint)
            || (!envelope.content_fingerprint.is_empty()
                && envelope.content_fingerprint != compatibility.content_fingerprint))
}

/// Writes a save through a temporary file and retains the previous file as a backup.
fn recoverable_write(path: &Path, text: &str) -> io::Result<()> {
    let temporary = temp_path(path);
    let backup = backup_path(path);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);

    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(path, &backup)?;
    }

    if let Err(error) = fs::rename(&temporary, path) {
        if backup.exists() && !path.exists() {
            let _ = fs::rename(&backup, path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

/// Top-level screens the player can navigate between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// Campaign selection and loading screen.
    StartMenu,

    /// Interactive story view.
    #[default]
    Story,

    /// Quest and event journal.
    Journal,

    /// World map.
    Map,

    /// Help and keyboard shortcuts.
    Help,

    /// Character creation flow.
    Creation,

    /// Learned recipe list and craft preview.
    Crafting,

    /// Starting kit and runtime inventory.
    Inventory,

    /// Campaign-authored runtime shop.
    Shop,

    /// Ruleset-driven known and prepared spell list.
    Spellbook,

    /// Ruleset-driven class spell progression choices.
    LevelUp,

    /// Spell selection for a prepared caster's long rest.
    LongRest,
}

#[derive(Debug, Clone)]
pub(crate) struct LongRestDraft {
    return_to: Screen,
    pub(crate) selected: usize,
    pub(crate) spells: Vec<ContentId>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JournalTab {
    #[default]
    Main,
    Side,
    Companion,
    Faction,
    Class,
    Completed,
}

impl JournalTab {
    pub(crate) const ALL: [Self; 6] = [
        Self::Main,
        Self::Side,
        Self::Companion,
        Self::Faction,
        Self::Class,
        Self::Completed,
    ];

    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::Side => "Side",
            Self::Companion => "Companion",
            Self::Faction => "Faction",
            Self::Class => "Class",
            Self::Completed => "Completed",
        }
    }

    pub(crate) fn shows(
        self,
        category: storyforge_core::QuestCategory,
        state: storyforge_core::QuestState,
    ) -> bool {
        use storyforge_core::{QuestCategory, QuestState};

        let tab = match state {
            QuestState::Hidden => return false,
            QuestState::Completed => Self::Completed,
            _ => match category {
                QuestCategory::Main => Self::Main,
                QuestCategory::Side => Self::Side,
                QuestCategory::Companion => Self::Companion,
                QuestCategory::Faction => Self::Faction,
                QuestCategory::Class => Self::Class,
            },
        };
        self == tab
    }
}

/// The active level-up section shown in the selection screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LevelUpMode {
    /// Select newly granted cantrips.
    Cantrips,
    /// Select newly granted leveled spells.
    Spells,
    /// Exchange previously known leveled spells.
    Replacements,
    /// Select newly granted Metamagic options.
    Metamagic,
    /// Select options from one ruleset-defined class progression category.
    FeatureChoices(usize),
    /// Review staged picks and apply the class level.
    Review,
}

/// Transient choices for a level-up, kept out of the save until confirmed.
#[derive(Debug, Clone)]
pub(crate) struct LevelUpWorkflow {
    /// The sole class whose next progression row is being applied.
    pub(crate) class_id: ContentId,
    /// Class level before the pending level.
    pub(crate) previous_level: u8,
    /// Class level after the pending level.
    pub(crate) next_level: u8,
    /// Hit die available on Review for this class, when the pack configures HP gains.
    pub(crate) hit_die: Option<u8>,
    /// Number of new cantrips required by the next progression row.
    pub(crate) cantrips_required: usize,
    /// Number of new leveled spells required by the next progression row.
    pub(crate) spells_required: usize,
    /// Maximum number of optional replacements allowed by the row.
    pub(crate) replacements_allowed: usize,
    /// Number of new Metamagic options required by the next progression row.
    pub(crate) metamagic_required: usize,
    /// Choice categories offered by the next class progression row.
    pub(crate) feature_choices: Vec<LevelUpChoiceGrant>,
    /// Highest spell level currently supported by the next row's slots.
    pub(crate) maximum_spell_level: u8,
    /// The spell choices staged for the core level-up command.
    pub(crate) selection: LevelUpSelection,
    /// Current section of the chooser.
    pub(crate) mode: LevelUpMode,
    /// Candidate cursor for the active section.
    pub(crate) selected: usize,
    /// Previously known spell awaiting its replacement choice.
    pub(crate) pending_replacement_source: Option<ContentId>,
    /// Feedback about an incomplete selection or rejected command.
    pub(crate) message: Option<String>,
}

type StagedFeatureChoices = (
    Vec<LevelUpChoiceGrant>,
    std::collections::BTreeMap<ContentId, Vec<ContentId>>,
);

fn option_matches_spell_level(
    option: &CharacterOptionDefinition,
    grant: &LevelUpChoiceGrant,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> bool {
    grant.spell_level.is_none_or(|spell_level| {
        character.spellcasting.known_spells.contains(&option.id)
            && catalog
                .spells
                .iter()
                .any(|spell| spell.id == option.id && spell.level == spell_level)
    })
}

/// The editable field in the identity form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IdentityField {
    /// Character name field.
    #[default]
    Name,
    /// Character pronouns field.
    Pronouns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// Dashboard panel that currently receives keyboard focus.
/// Dashboard panel that currently receives keyboard focus.
pub enum Focus {
    /// Main narrative panel. Will later support scrolling prose.
    #[default]
    Story,

    /// Action list or choice list.
    Actions,

    /// Character summary panel.
    Character,

    /// Quest tracker panel.
    Quest,

    /// Event or combat log.
    Log,

    /// Inventory sidebar.
    Inventory,
}

/// Which authoritative inventory model supplied a displayed item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InventoryEntrySource {
    /// A creation-time item grant retained on the character aggregate.
    StartingKit,
    /// An item held by the runtime game inventory.
    Carried,
}

/// Display data assembled from character, game, and ruleset state.
#[derive(Debug, Clone)]
pub(crate) struct InventoryEntry {
    pub(crate) definition_id: ContentId,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) source: InventoryEntrySource,
    pub(crate) quantity: u32,
    pub(crate) unique_instance: Option<ItemInstanceId>,
    pub(crate) quality: Option<ItemQuality>,
    pub(crate) use_effect: Option<ItemUseEffect>,
    pub(crate) charges: Option<u16>,
    pub(crate) kind: Option<String>,
    pub(crate) slot_cost: Option<u16>,
    pub(crate) equipment_slot: Option<EquipmentSlot>,
    pub(crate) equipped_slot: Option<EquipmentSlot>,
    pub(crate) requires_attunement: bool,
    pub(crate) attuned: bool,
    pub(crate) quest_item: bool,
    pub(crate) effects: Vec<String>,
    pub(crate) tags: Vec<String>,
}

/// Whether the shop screen lists products to buy or owned items to sell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ShopMode {
    #[default]
    Buy,
    Sell,
}

/// Which direction the spellbook's Flexible Casting chooser is operating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlexibleCastingMode {
    CreateSlot,
    ConvertSlot,
}

/// Unsaved Flexible Casting choice shown before the core command is dispatched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FlexibleCastingDraft {
    pub(crate) mode: FlexibleCastingMode,
    pub(crate) slot_level: u8,
}

/// Display data derived from an active campaign shop and current inventory.
#[derive(Debug, Clone)]
pub(crate) struct ShopEntry {
    pub(crate) shop_id: ContentId,
    pub(crate) shop_title: String,
    pub(crate) item_id: ContentId,
    pub(crate) item_title: String,
    pub(crate) description: String,
    pub(crate) stock: u32,
    pub(crate) owned_quantity: u32,
    pub(crate) max_quantity: u32,
    pub(crate) unique_instance: Option<ItemInstanceId>,
    pub(crate) unit_price: Option<Money>,
    pub(crate) modifiers: PriceModifiers,
    pub(crate) price_error: Option<String>,
    pub(crate) blocked_reason: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        // Temporary bootstrap scene.
        //
        // Later guides will load this from the campaign manifest instead of
        // hard-coding it here.
        let active_scene = ContentId::new("academy.scene.arrival")
            .expect("temporary built-in scene ID should be valid");

        Self {
            should_quit: false,
            screen: Screen::Creation,
            focus: Focus::default(),
            selected_tab: 0,

            // Create the deterministic gameplay engine.
            //
            // Seed `42` is used temporarily during development so gameplay is
            // completely reproducible. Future save files will provide the seed.
            engine: GameEngine::new(GameState::new(active_scene), 42),

            // Start neutral until a pack-backed house or the theme shortcut
            // supplies a more specific palette.
            theme_id: ThemeId::Neutral,
            theme: Theme::default(),

            // Inventory starts closed; rows are derived from gameplay and
            // character state whenever an inventory view is rendered.
            inventory_open: false,
            character_open: false,
            inventory_selected: 0,
            crafting_selected: 0,
            shop_selected: 0,
            shop_quantity: 1,
            shop_mode: ShopMode::default(),
            spellbook_selected: 0,
            spellbook_cast_pending: false,
            spellbook_cast_target: CombatTarget::Player,
            spellbook_cast_area_center_feet_from_player: None,
            spellbook_cast_condition: None,
            spellbook_cast_held_object: None,
            spellbook_cast_drop_direction: None,
            spellbook_cast_slot: None,
            spellbook_cast_free_resource: None,
            spellbook_cast_metamagic_options: Vec::new(),
            spellbook_cast_fierce_spell_level_increase: 0,
            spellbook_cast_resistant_spell_level_increase: 0,
            spellbook_metamagic_selection_open: false,
            spellbook_metamagic_cursor: 0,
            flexible_casting_draft: None,
            level_up: None,
            level_up_message: None,

            scroll: ScrollState::default(),

            // Tests use a campaign-less app so they do not depend on the
            // filesystem. The main executable loads the real campaign before
            // starting the TUI.
            campaign: None,
            campaign_choices: Vec::new(),
            campaign_selected: 0,
            start_menu_page: StartMenuPage::Home,
            start_menu_selected: 0,
            creation: CharacterCreationState::new(19),
            creation_selected: 0,
            creation_details_open: false,
            identity_field: IdentityField::default(),
            creation_message: None,
            pronoun_selected: 0,
            creation_log: Vec::new(),
            character: None,
            ability_pool_selected: 0,
            dice_tray: DiceTray::default(),
            world_route_selected: 0,
            journal_tab: JournalTab::default(),
            long_rest: None,
        }
    }
}

impl App {
    /// Discovers campaign directories for the start menu without starting one.
    ///
    /// Invalid campaigns remain visible with their diagnostic summary so a
    /// content author can see why a campaign cannot be launched.
    pub fn campaign_menu(root: &Path) -> Result<Self> {
        let mut choices = Vec::new();
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let fallback_title = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("Unnamed campaign")
                .to_owned();
            match load_campaign(&path) {
                Ok(campaign) => {
                    let diagnostics = validate_campaign(&campaign);
                    let errors = diagnostics
                        .iter()
                        .filter(|diagnostic| {
                            diagnostic.severity == storyforge_content::Severity::Error
                        })
                        .count();
                    choices.push(CampaignMenuEntry {
                        path,
                        title: campaign.manifest.name.clone(),
                        ruleset: campaign.manifest.rules_profile.to_string(),
                        error: (errors > 0).then(|| format!("{errors} validation error(s)")),
                    });
                }
                Err(error) => choices.push(CampaignMenuEntry {
                    path,
                    title: fallback_title,
                    ruleset: "unavailable".to_owned(),
                    error: Some(error.to_string()),
                }),
            }
        }
        choices.sort_by(|left, right| left.title.cmp(&right.title));
        let mut app = Self {
            screen: Screen::StartMenu,
            campaign_choices: choices,
            start_menu_page: StartMenuPage::Home,
            ..Self::default()
        };
        app.focus = Focus::Actions;
        Ok(app)
    }

    /// Loads a campaign pack and starts the engine at its entry scene.
    ///
    /// The campaign is validated before the TUI starts. If validation produces
    /// any errors, the app refuses to launch so players never see broken
    /// content.
    ///
    /// # Errors
    ///
    /// Returns an error when the campaign cannot be read or has validation
    /// errors.
    pub fn load_pack(path: &Path) -> Result<Self> {
        Self::load_pack_mode(path, CampaignLaunchMode::Load)
    }

    /// Loads a campaign without resuming its autosave.
    fn load_new_pack(path: &Path) -> Result<Self> {
        Self::load_pack_mode(path, CampaignLaunchMode::New)
    }

    /// Loads a validated campaign in either new or resume mode.
    fn load_pack_mode(path: &Path, mode: CampaignLaunchMode) -> Result<Self> {
        let campaign = load_campaign(path)?;
        let diagnostics = validate_campaign(&campaign);
        let error_count = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == storyforge_content::Severity::Error)
            .count();

        if error_count > 0 {
            return Err(color_eyre::eyre::eyre!(
                "campaign validation failed with {error_count} error(s)"
            ));
        }

        let LoadedSave {
            envelope: save,
            notice,
            needs_rewrite: save_needs_rewrite,
        } = if mode == CampaignLaunchMode::Load {
            load_save(&campaign)?
        } else {
            LoadedSave {
                envelope: None,
                notice: None,
                needs_rewrite: false,
            }
        };
        let mut needs_rewrite = save_needs_rewrite;
        let ruleset_id = campaign.ruleset.manifest.id.clone();
        let ruleset_fingerprint = campaign.ruleset.fingerprint.clone();
        let state = match save.as_ref() {
            Some(save) => save.payload.game.clone(),
            None => initial_game_state(&campaign)?,
        };
        let has_character = save
            .as_ref()
            .and_then(|save| save.payload.game.player_character.as_ref())
            .is_some();

        let dice_history = save
            .as_ref()
            .map_or_else(Vec::new, |save| save.payload.dice_log.clone());
        let mut app = Self {
            engine: campaign_engine(state, &campaign)?,
            campaign: Some(campaign),
            creation: save
                .as_ref()
                .map_or_else(CharacterCreationState::new_random, |save| {
                    save.payload.creation.clone()
                }),
            creation_log: save
                .as_ref()
                .map_or_else(Vec::new, |save| save.payload.creation_log.clone()),
            character: save
                .as_ref()
                .and_then(|save| save.payload.game.player_character.clone()),
            creation_message: notice,
            screen: if has_character {
                Screen::Story
            } else {
                Screen::Creation
            },
            ..Self::default()
        };
        if save.is_none()
            && app
                .campaign
                .as_ref()
                .is_some_and(|campaign| !campaign.ruleset.catalog.creation_steps.is_empty())
        {
            app.creation.stage = CreationStage::Configured;
            app.creation.configured_step = 0;
        }
        app.initialize_world();
        if app.engine.state().character.is_none()
            && let Some(legacy) = app.engine.state().player_character.as_ref()
        {
            let aggregate = CharacterAggregate::from_legacy_with_catalog(
                legacy,
                ruleset_id,
                ruleset_fingerprint,
                &app.campaign
                    .as_ref()
                    .expect("loaded app campaign should be present")
                    .ruleset
                    .catalog,
            )?;
            app.engine.dispatch(GameCommand::InstallCharacterAggregate {
                character: Box::new(aggregate),
            });
            needs_rewrite = true;
        }
        app.dice_tray.restore_history(dice_history);
        if needs_rewrite {
            app.persist_save()?;
        }
        Ok(app)
    }

    /// Loads the highlighted campaign and replaces the start-menu state.
    fn confirm_campaign_selection(&mut self, mode: CampaignLaunchMode) {
        let Some(choice) = self.campaign_choices.get(self.campaign_selected).cloned() else {
            self.creation_message = Some("No campaigns were found.".to_owned());
            return;
        };
        if let Some(error) = choice.error {
            self.creation_message = Some(format!("{} cannot start: {error}", choice.title));
            return;
        }
        let result = match mode {
            CampaignLaunchMode::New => Self::load_new_pack(&choice.path),
            CampaignLaunchMode::Load => Self::load_pack(&choice.path),
        };
        match result {
            Ok(app) => *self = app,
            Err(error) => self.creation_message = Some(error.to_string()),
        }
    }

    /// Installs the campaign world for new saves while preserving loaded worlds.
    fn initialize_world(&mut self) {
        let Some(campaign) = self.campaign.as_ref() else {
            return;
        };
        if self.engine.state().world.is_some() {
            return;
        }
        let Some(start) = campaign.world.locations.iter().find(|location| {
            campaign
                .world
                .starting_location
                .as_ref()
                .is_some_and(|id| location.id == *id)
        }) else {
            return;
        };
        let world = storyforge_core::WorldState::new(
            start.id.clone(),
            start.can_rest,
            campaign.world.schedules.clone(),
        );
        self.engine.dispatch(GameCommand::InstallWorld {
            world: Box::new(world),
        });
    }

    /// Writes the completed character and creation state for the next launch.
    fn persist_save(&self) -> Result<()> {
        let Some(campaign) = &self.campaign else {
            return Ok(());
        };
        let save = SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            campaign_id: campaign.manifest.id.clone(),
            ruleset_id: campaign.ruleset.manifest.id.to_string(),
            ruleset_version: campaign.ruleset.manifest.version.clone(),
            ruleset_fingerprint: campaign.ruleset.fingerprint.clone(),
            slot: SaveSlot::Autosave,
            content_fingerprint: campaign.fingerprint.clone(),
            payload: SavePayload {
                creation: self.creation.clone(),
                game: self.engine.state().clone(),
                creation_log: self.creation_log.clone(),
                dice_log: self.dice_tray.history.clone(),
            },
        };
        let text = ron::ser::to_string_pretty(&save, ron::ser::PrettyConfig::default())?;
        recoverable_write(&save_path(campaign), &text)?;
        Ok(())
    }

    /// Returns the scene definition that matches the engine's active scene.
    #[must_use]
    pub(crate) fn active_scene(&self) -> Option<&SceneDefinition> {
        self.campaign
            .as_ref()
            .and_then(|campaign| campaign.scene(&self.engine.state().active_scene))
    }

    /// Pairs authored journal text with progress from the current run.
    pub(crate) fn tracked_quests(
        &self,
    ) -> impl Iterator<
        Item = (
            &storyforge_core::QuestDefinition,
            &storyforge_core::QuestProgress,
        ),
    > {
        self.campaign
            .iter()
            .flat_map(|campaign| &campaign.quests.quests)
            .filter_map(|quest| {
                let progress = self.engine.state().quests.get(&quest.id)?;
                (progress.state != storyforge_core::QuestState::Hidden).then_some((quest, progress))
            })
    }

    /// Returns routes leaving the authoritative current location.
    pub(crate) fn available_routes(&self) -> Vec<&storyforge_content::RouteDefinition> {
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        let Some(world) = &self.engine.state().world else {
            return Vec::new();
        };
        campaign
            .world
            .routes
            .iter()
            .filter(|route| route.from == world.current_location)
            .collect()
    }

    /// Returns the display title for a world location.
    pub(crate) fn location_title(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .world
                    .locations
                    .iter()
                    .find(|location| &location.id == id)
            })
            .map_or_else(|| id.to_string(), |location| location.title.clone())
    }

    /// Returns campaign recipes known by the current character.
    #[must_use]
    pub(crate) fn known_crafting_recipes(&self) -> Vec<&storyforge_core::RecipeDefinition> {
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        campaign
            .recipes
            .recipes
            .iter()
            .filter(|recipe| self.engine.state().known_recipes.contains(&recipe.id))
            .collect()
    }

    /// Returns the current character's known spells in their stored order.
    #[must_use]
    pub(crate) fn spellbook_entries(&self) -> Vec<&SpellDefinition> {
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        let Some(campaign) = self.campaign.as_ref() else {
            return Vec::new();
        };
        if let Some(pending) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.pending_enemy_attack.as_ref())
        {
            return pending
                .available_spells
                .iter()
                .filter_map(|spell_id| {
                    campaign
                        .ruleset
                        .catalog
                        .spells
                        .iter()
                        .find(|spell| &spell.id == spell_id)
                })
                .collect();
        }
        let pending_spell_reaction = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some());
        character
            .spellcasting
            .known_spells
            .iter()
            .filter_map(|spell_id| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| &spell.id == spell_id)
            })
            .filter(|spell| {
                !pending_spell_reaction
                    || (spell.casting.reaction_trigger
                        == Some(storyforge_core::SpellReactionTrigger::WhenOpponentCastsSpell)
                        && spell.effects.iter().any(|effect| {
                            matches!(effect, SpellEffect::InterruptHostileSpell { .. })
                        }))
            })
            .collect()
    }

    /// Resolves the active class's spell preparation policy from core rules.
    ///
    /// A missing profile leaves the spellbook view-only. Multiclass errors are
    /// retained for display rather than guessed at in the TUI.
    pub(crate) fn spellbook_preparation_policy(&self) -> Result<Option<SpellPreparation>, String> {
        let (Some(campaign), Some(character)) = (
            self.campaign.as_ref(),
            self.engine.state().character.as_ref(),
        ) else {
            return Ok(None);
        };
        campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .map(|rules| rules.map(|rules| rules.preparation_policy()))
            .map_err(|error| error.to_string())
    }

    /// Returns the creation grants and runtime items currently owned by the character.
    #[must_use]
    pub(crate) fn inventory_entries(&self) -> Vec<InventoryEntry> {
        let state = self.engine.state();
        let mut entries = Vec::new();

        if let Some(character) = &state.character {
            for item in &character.inventory {
                if let Some(index) = entries.iter().position(|entry: &InventoryEntry| {
                    entry.source == InventoryEntrySource::StartingKit
                        && entry.definition_id == *item
                }) {
                    entries[index].quantity = entries[index].quantity.saturating_add(1);
                } else {
                    entries.push(self.make_inventory_entry(
                        item,
                        InventoryEntrySource::StartingKit,
                        1,
                        None,
                    ));
                }
            }
        }

        for (item, quantity) in state.inventory.stacks() {
            entries.push(self.make_inventory_entry(
                item,
                InventoryEntrySource::Carried,
                *quantity,
                None,
            ));
        }
        for instance in state.inventory.unique_items().values() {
            entries.push(self.make_inventory_entry(
                &instance.definition_id,
                InventoryEntrySource::Carried,
                1,
                Some(instance),
            ));
        }
        entries
    }

    /// Returns shop rows available at the authoritative current world location.
    #[must_use]
    pub(crate) fn shop_entries(&self) -> Vec<ShopEntry> {
        let state = self.engine.state();
        let Some(world) = state.world.as_ref() else {
            return Vec::new();
        };
        if world.journey.is_some() {
            return Vec::new();
        }
        let Some(campaign) = self.campaign.as_ref() else {
            return Vec::new();
        };
        let owned_entries = if self.shop_mode == ShopMode::Sell {
            self.inventory_entries()
        } else {
            Vec::new()
        };
        campaign
            .shops
            .shops
            .iter()
            .filter(|shop| shop.location == world.current_location)
            .flat_map(|definition| {
                shop_entries_for_definition(
                    state,
                    campaign,
                    definition,
                    self.shop_mode,
                    &owned_entries,
                )
            })
            .collect()
    }

    /// Returns the selected row's current, revision-bound total quote.
    pub(crate) fn shop_quote_total(&self, entry: &ShopEntry) -> Result<Money, String> {
        let quantity = self.shop_quantity.min(entry.max_quantity).max(1);
        let shop = self
            .engine
            .state()
            .shops
            .get(&entry.shop_id)
            .ok_or_else(|| format!("shop `{}` is not available", entry.shop_id))?;
        match self.shop_mode {
            ShopMode::Buy => shop
                .quote_buy(&entry.item_id, quantity)
                .map(|quote| quote.total())
                .map_err(|error| error.to_string()),
            ShopMode::Sell => shop
                .quote_sell(&entry.item_id, quantity)
                .map(|quote| quote.total())
                .map_err(|error| error.to_string()),
        }
    }

    /// Returns the loaded runtime inventory's used and maximum slot count.
    #[must_use]
    pub(crate) fn inventory_usage(&self) -> Option<(u64, u16)> {
        let campaign = self.campaign.as_ref()?;
        let rules = campaign.ruleset.inventory_rules().ok()?;
        let inventory = &self.engine.state().inventory;
        Some((
            inventory.used_slots(&rules).ok()?,
            inventory.capacity_slots(),
        ))
    }

    fn make_inventory_entry(
        &self,
        definition_id: &ContentId,
        source: InventoryEntrySource,
        quantity: u32,
        instance: Option<&ItemInstance>,
    ) -> InventoryEntry {
        let state = self.engine.state();
        let definition = self.campaign.as_ref().and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| &item.id == definition_id)
        });
        let profile = definition.and_then(|item| item.inventory.as_ref());
        let equipped_slot = instance.and_then(|instance| {
            [
                EquipmentSlot::Wand,
                EquipmentSlot::Robe,
                EquipmentSlot::AccessoryOne,
                EquipmentSlot::AccessoryTwo,
                EquipmentSlot::Utility,
                EquipmentSlot::FamiliarGear,
            ]
            .into_iter()
            .find(|slot| state.equipment.equipped_in(*slot) == Some(instance.instance_id))
        });
        let effects = definition.map_or_else(Vec::new, |item| {
            let derived = self
                .campaign
                .as_ref()
                .map(|campaign| campaign.ruleset.catalog.derived.as_slice())
                .unwrap_or_default();
            item.modifiers
                .iter()
                .map(|(target, formulas)| {
                    let title = derived
                        .iter()
                        .find(|value| &value.id == target)
                        .map_or_else(|| target.to_string(), |value| value.title.clone());
                    format!(
                        "{title}: {}",
                        formulas
                            .iter()
                            .map(|formula| format!("{formula:?}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
                .collect()
        });

        InventoryEntry {
            definition_id: definition_id.clone(),
            title: instance
                .and_then(|instance| instance.custom_name.clone())
                .or_else(|| definition.map(|item| item.title.clone()))
                .unwrap_or_else(|| definition_id.to_string()),
            description: definition.map_or_else(
                || "No item description is available in the active ruleset.".to_owned(),
                |item| item.description.clone(),
            ),
            source,
            quantity,
            unique_instance: instance.map(|instance| instance.instance_id),
            quality: instance.map(|instance| instance.quality),
            use_effect: definition
                .zip(instance)
                .and_then(|(definition, instance)| definition.use_effects.get(&instance.quality))
                .cloned(),
            charges: instance.and_then(|instance| instance.charges),
            kind: definition.map(|item| format!("{:?}", item.kind)),
            slot_cost: profile.map(|profile| profile.slot_cost),
            equipment_slot: profile.and_then(|profile| profile.equipment_slot),
            equipped_slot,
            requires_attunement: profile.is_some_and(|profile| profile.requires_attunement),
            attuned: instance.is_some_and(|instance| {
                state
                    .equipment
                    .attuned_items()
                    .contains(&instance.instance_id)
            }),
            quest_item: profile.is_some_and(|profile| profile.quest_item)
                || state.inventory.quest_items().contains(definition_id),
            effects,
            tags: definition.map_or_else(Vec::new, |item| {
                item.tags.iter().map(ToString::to_string).collect()
            }),
        }
    }

    fn activate_inventory_selection(&mut self) {
        let Some(entry) = self
            .inventory_entries()
            .get(self.inventory_selected)
            .cloned()
        else {
            return;
        };
        let Some(instance) = entry.unique_instance else {
            self.creation_message = Some(match entry.source {
                InventoryEntrySource::StartingKit => {
                    "Starting-kit grants are shown from character data; this entry is not a runtime instance.".to_owned()
                }
                InventoryEntrySource::Carried => {
                    "This stack has no direct inventory action.".to_owned()
                }
            });
            return;
        };

        let state = self.engine.state();
        let (command, message) = if state.equipment.contains_instance(instance) {
            (ItemCommand::UnequipItem { instance }, "Item unequipped.")
        } else if entry.requires_attunement && !entry.attuned {
            (
                ItemCommand::AttuneItem { instance },
                "Item attuned. Select it again to equip it.",
            )
        } else if entry.use_effect.is_some() {
            (ItemCommand::UseItem { instance }, "Item consumed.")
        } else if entry.equipment_slot.is_some() {
            (ItemCommand::EquipItem { instance }, "Item equipped.")
        } else {
            self.creation_message =
                Some("This item has no configured equipment action.".to_owned());
            return;
        };
        self.dispatch_inventory_command(command, message);
    }

    fn unattune_inventory_selection(&mut self) {
        let Some(entry) = self
            .inventory_entries()
            .get(self.inventory_selected)
            .cloned()
        else {
            return;
        };
        let Some(instance) = entry.unique_instance else {
            self.creation_message = Some("Select a runtime item instance first.".to_owned());
            return;
        };
        if !entry.attuned {
            self.creation_message = Some("This item is not attuned.".to_owned());
            return;
        }
        self.dispatch_inventory_command(
            ItemCommand::UnattuneItem { instance },
            "Item is no longer attuned.",
        );
    }

    fn dispatch_inventory_command(&mut self, command: ItemCommand, success: &str) {
        let events = self.engine.dispatch(GameCommand::Item(Box::new(command)));
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            GameEvent::Item(item_event) => match item_event.as_ref() {
                ItemEvent::ItemCommandRejected { reason } => Some(reason.clone()),
                _ => None,
            },
            _ => None,
        });
        if let Some(reason) = rejection {
            self.creation_message = Some(reason);
            return;
        }
        let usage_message = events.iter().find_map(|event| {
            if let GameEvent::Item(item) = event
                && let ItemEvent::ItemUsed(resolution) = item.as_ref()
            {
                let hp = resolution.current_hp - resolution.previous_hp.max(0);
                let mut message = format!("Drank {} and restored {hp} HP.", resolution.title);
                if let Some(status) = &resolution.scene_status
                    && self
                        .engine
                        .state()
                        .scene_conditions
                        .contains_key(&status.id)
                {
                    message.push(' ');
                    message.push_str(&status.title);
                    message.push_str(" until the scene changes.");
                }
                Some(message)
            } else {
                None
            }
        });
        if usage_message.is_some() {
            self.inventory_selected = self
                .inventory_selected
                .min(self.inventory_entries().len().saturating_sub(1));
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = match self.persist_save() {
            Ok(()) => Some(usage_message.unwrap_or_else(|| success.to_owned())),
            Err(error) => Some(error.to_string()),
        };
    }

    fn move_shop_selection(&mut self, direction: isize) {
        let count = self.shop_entries().len();
        if count == 0 {
            self.shop_selected = 0;
            self.shop_quantity = 1;
            return;
        }
        self.shop_selected = self
            .shop_selected
            .saturating_add_signed(direction)
            .min(count - 1);
        self.shop_quantity = 1;
    }

    fn adjust_shop_quantity(&mut self, direction: isize) {
        let Some(entry) = self.shop_entries().get(self.shop_selected).cloned() else {
            self.shop_quantity = 1;
            return;
        };
        let maximum = entry.max_quantity.max(1);
        self.shop_quantity = self
            .shop_quantity
            .saturating_add_signed(i32::try_from(direction).unwrap_or(0))
            .clamp(1, maximum);
    }

    fn confirm_shop_selection(&mut self) {
        let Some(entry) = self.shop_entries().get(self.shop_selected).cloned() else {
            self.creation_message = Some(match self.shop_mode {
                ShopMode::Buy => "No products are available at this location.".to_owned(),
                ShopMode::Sell => "No owned items are accepted by this shop.".to_owned(),
            });
            return;
        };
        if let Some(reason) = entry.blocked_reason {
            self.creation_message = Some(reason);
            return;
        }
        if let Some(reason) = entry.price_error {
            self.creation_message = Some(reason);
            return;
        }

        let quantity = self.shop_quantity.min(entry.max_quantity).max(1);
        let command = (|| {
            let shop = self
                .engine
                .state()
                .shops
                .get(&entry.shop_id)
                .ok_or_else(|| format!("shop `{}` is not available", entry.shop_id))?;
            match self.shop_mode {
                ShopMode::Buy => shop
                    .quote_buy(&entry.item_id, quantity)
                    .map(|quote| ItemCommand::BuyItem { quote })
                    .map_err(|error| error.to_string()),
                ShopMode::Sell => shop
                    .quote_sell(&entry.item_id, quantity)
                    .map(|quote| match entry.unique_instance {
                        Some(instance) => ItemCommand::SellUniqueItem { quote, instance },
                        None => ItemCommand::SellStack { quote },
                    })
                    .map_err(|error| error.to_string()),
            }
        })();
        let (command, success) = match (self.shop_mode, command) {
            (_, Err(reason)) => {
                self.creation_message = Some(reason);
                return;
            }
            (ShopMode::Buy, Ok(command)) => (command, "Purchase completed."),
            (ShopMode::Sell, Ok(command)) => (command, "Sale completed."),
        };
        self.dispatch_inventory_command(command, success);
    }

    /// Moves the highlighted spell within the known-spell list.
    fn move_spellbook_selection(&mut self, direction: isize) {
        self.flexible_casting_draft = None;
        self.spellbook_cast_pending = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        let count = self.spellbook_entries().len();
        if count == 0 {
            self.spellbook_selected = 0;
            return;
        }
        self.spellbook_selected = self
            .spellbook_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    fn explain_spell_preparation(&mut self) {
        self.creation_message = match self.spellbook_preparation_policy() {
            Ok(Some(SpellPreparation::Prepared { .. })) => {
                Some("Press r to prepare spells during a long rest.".to_owned())
            }
            Ok(Some(SpellPreparation::KnownSpells)) => Some(
                "This profile uses spells known; it does not prepare spells at rest.".to_owned(),
            ),
            Ok(None) => None,
            Err(reason) => Some(format!("Spell preparation is unavailable: {reason}")),
        };
    }

    pub(crate) fn long_rest_spell_options(&self) -> Vec<&SpellDefinition> {
        self.spellbook_entries()
            .into_iter()
            .filter(|spell| spell.level > 0)
            .collect()
    }

    fn begin_long_rest(&mut self) {
        if !matches!(
            self.spellbook_preparation_policy(),
            Ok(Some(SpellPreparation::Prepared { .. }))
        ) {
            self.dispatch_world_command(GameCommand::Rest);
            return;
        }
        let Some(character) = self.engine.state().character.as_ref() else {
            return;
        };
        let spells = character.spellcasting.prepared_spells.clone();
        self.creation_message = self.engine.preview_long_rest_preparation(&spells).err();
        self.long_rest = Some(LongRestDraft {
            return_to: self.screen,
            selected: 0,
            spells,
        });
        self.screen = Screen::LongRest;
    }

    fn update_long_rest(&mut self, action: UiAction) {
        let option_count = self.long_rest_spell_options().len();
        let Some(draft) = self.long_rest.as_mut() else {
            return;
        };
        match action {
            UiAction::MoveUp => draft.selected = draft.selected.saturating_sub(1),
            UiAction::MoveDown => {
                draft.selected = (draft.selected + 1).min(option_count.saturating_sub(1));
            }
            UiAction::Confirm => self.toggle_long_rest_spell(),
            UiAction::Rest => self.finish_long_rest(),
            UiAction::Back => {
                self.screen = draft.return_to;
                self.long_rest = None;
                self.creation_message = None;
            }
            UiAction::Quit => self.should_quit = true,
            _ => {}
        }
    }

    fn toggle_long_rest_spell(&mut self) {
        let Some(draft) = self.long_rest.as_ref() else {
            return;
        };
        let Some(spell) = self
            .long_rest_spell_options()
            .get(draft.selected)
            .map(|spell| spell.id.clone())
        else {
            return;
        };
        let mut spells = draft.spells.clone();
        if spells.contains(&spell) {
            spells.retain(|id| id != &spell);
        } else {
            spells.push(spell);
        }
        self.creation_message = self.engine.preview_long_rest_preparation(&spells).err();
        if let Some(draft) = self.long_rest.as_mut() {
            draft.spells = spells;
        }
    }

    fn finish_long_rest(&mut self) {
        let Some(draft) = self.long_rest.as_ref() else {
            return;
        };
        let events = self.engine.dispatch(GameCommand::RestWithPreparation {
            spells: draft.spells.clone(),
        });
        if let [GameEvent::CommandRejected { reason }] = events.as_slice() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.screen = draft.return_to;
        self.long_rest = None;
        self.sync_character_from_engine();
        self.creation_message = self.persist_save().err().map(|error| error.to_string());
    }

    fn spellbook_cast_slot_options(&self) -> Vec<u8> {
        let entries = self.spellbook_entries();
        let Some(spell) = entries.get(self.spellbook_selected) else {
            return Vec::new();
        };
        if spell.level == 0 {
            return Vec::new();
        }
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        let mut levels =
            character
                .spellcasting
                .slots
                .iter()
                .filter_map(|(level, resource)| {
                    (*level >= spell.level && resource.current > 0).then_some(*level)
                })
                .chain(character.spellcasting.temporary_slots.iter().filter_map(
                    |(level, count)| (*level >= spell.level && *count > 0).then_some(*level),
                ))
                .collect::<Vec<_>>();
        levels.sort_unstable();
        levels.dedup();
        levels
    }

    fn flexible_casting_data(
        &self,
    ) -> Option<(FlexibleCastingProfile, ContentId, CharacterResource)> {
        let (campaign, character) = (
            self.campaign.as_ref()?,
            self.engine.state().character.as_ref()?,
        );
        let [class] = character.classes.as_slice() else {
            return None;
        };
        let profile = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)?;
        let flexible = profile.flexible_casting.as_ref()?;
        if class.level < flexible.minimum_class_level {
            return None;
        }
        let magic = campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .ok()??;
        let resource_id = magic.sorcery_point_resource()?.clone();
        let resource = *character.resources.get(&resource_id)?;
        Some((flexible.clone(), resource_id, resource))
    }

    fn flexible_casting_slot_levels(&self, mode: FlexibleCastingMode) -> Vec<u8> {
        let Some((profile, _, sorcery_points)) = self.flexible_casting_data() else {
            return Vec::new();
        };
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.bonus_action_used || combat.outcome.is_some())
        {
            return Vec::new();
        }
        match mode {
            FlexibleCastingMode::CreateSlot => profile
                .create_slot_costs
                .iter()
                .filter_map(|(level, cost)| {
                    (sorcery_points.current >= i32::from(*cost)).then_some(*level)
                })
                .collect(),
            FlexibleCastingMode::ConvertSlot => {
                let mut levels = character
                    .spellcasting
                    .slots
                    .iter()
                    .filter_map(|(level, slot)| {
                        (slot.current > 0
                            && slot.current <= slot.maximum
                            && sorcery_points.current + i32::from(*level) <= sorcery_points.maximum)
                            .then_some(*level)
                    })
                    .chain(character.spellcasting.temporary_slots.iter().filter_map(
                        |(level, count)| {
                            (*count > 0
                                && sorcery_points.current + i32::from(*level)
                                    <= sorcery_points.maximum)
                                .then_some(*level)
                        },
                    ))
                    .collect::<Vec<_>>();
                levels.sort_unstable();
                levels.dedup();
                levels
            }
        }
    }

    fn begin_flexible_casting(&mut self) {
        if self.spellbook_cast_pending {
            self.creation_message =
                Some("Finish or cancel the staged spell cast first.".to_owned());
            return;
        }
        if self.flexible_casting_data().is_none() {
            self.creation_message = Some(
                "Flexible Casting is unavailable for this character's class or level.".to_owned(),
            );
            return;
        }
        if let Some(combat) = self.engine.state().combat.as_ref() {
            if combat.outcome.is_some() {
                self.creation_message =
                    Some("Flexible Casting is unavailable after a duel has ended.".to_owned());
                return;
            }
            if combat.bonus_action_used {
                self.creation_message =
                    Some("The bonus action has already been used this round.".to_owned());
                return;
            }
        }
        let create_levels = self.flexible_casting_slot_levels(FlexibleCastingMode::CreateSlot);
        let convert_levels = self.flexible_casting_slot_levels(FlexibleCastingMode::ConvertSlot);
        let (mode, levels) = if create_levels.is_empty() {
            (FlexibleCastingMode::ConvertSlot, convert_levels)
        } else {
            (FlexibleCastingMode::CreateSlot, create_levels)
        };
        let Some(slot_level) = levels.first().copied() else {
            self.creation_message =
                Some("No Flexible Casting conversion is currently affordable.".to_owned());
            return;
        };
        self.spellbook_cast_pending = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.flexible_casting_draft = Some(FlexibleCastingDraft { mode, slot_level });
        self.creation_message = None;
    }

    fn cycle_flexible_casting_mode(&mut self) {
        let Some(draft) = self.flexible_casting_draft else {
            return;
        };
        let next_mode = match draft.mode {
            FlexibleCastingMode::CreateSlot => FlexibleCastingMode::ConvertSlot,
            FlexibleCastingMode::ConvertSlot => FlexibleCastingMode::CreateSlot,
        };
        let levels = self.flexible_casting_slot_levels(next_mode);
        if let Some(slot_level) = levels.first().copied() {
            self.flexible_casting_draft = Some(FlexibleCastingDraft {
                mode: next_mode,
                slot_level,
            });
            self.creation_message = None;
        }
    }

    fn move_flexible_casting_slot(&mut self, direction: isize) {
        let Some(mut draft) = self.flexible_casting_draft else {
            return;
        };
        let levels = self.flexible_casting_slot_levels(draft.mode);
        let Some(current) = levels.iter().position(|level| *level == draft.slot_level) else {
            return;
        };
        let next = current
            .saturating_add_signed(direction)
            .min(levels.len() - 1);
        if let Some(slot_level) = levels.get(next) {
            draft.slot_level = *slot_level;
            self.flexible_casting_draft = Some(draft);
        }
    }

    fn confirm_flexible_casting(&mut self) {
        let Some(draft) = self.flexible_casting_draft else {
            return;
        };
        let action = match draft.mode {
            FlexibleCastingMode::CreateSlot => FlexibleCastingAction::CreateSlot {
                slot_level: draft.slot_level,
            },
            FlexibleCastingMode::ConvertSlot => FlexibleCastingAction::ConvertSlot {
                slot_level: draft.slot_level,
            },
        };
        let events = self
            .engine
            .dispatch(GameCommand::FlexibleCasting { action });
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.flexible_casting_draft = None;
        self.creation_message = match self.persist_save() {
            Ok(()) => Some("Flexible Casting conversion completed.".to_owned()),
            Err(error) => Some(format!("Conversion succeeded, but save failed: {error}")),
        };
    }

    pub(crate) fn spellbook_flexible_casting_status(&self) -> Option<String> {
        let (profile, _, resource) = self.flexible_casting_data()?;
        let character = self.engine.state().character.as_ref()?;
        let temporary = character
            .spellcasting
            .temporary_slots
            .iter()
            .map(|(level, count)| format!("Level {level} × {count}"))
            .collect::<Vec<_>>();
        let mut status = format!("Sorcery Points: {}/{}", resource.current, resource.maximum);
        if temporary.is_empty() {
            status.push_str("\nTemporary slots: none");
        } else {
            let _ = write!(
                status,
                "\nTemporary slots (lost on long rest): {}",
                temporary.join(", ")
            );
        }
        if let Some(draft) = self.flexible_casting_draft {
            let conversion = match draft.mode {
                FlexibleCastingMode::CreateSlot => {
                    let cost = profile
                        .create_slot_costs
                        .get(&draft.slot_level)
                        .copied()
                        .unwrap_or_default();
                    format!(
                        "Create level {} slot for {} Sorcery Points",
                        draft.slot_level, cost
                    )
                }
                FlexibleCastingMode::ConvertSlot => format!(
                    "Convert one level {} slot into {} Sorcery Points",
                    draft.slot_level, draft.slot_level
                ),
            };
            let _ = write!(
                status,
                "\n{conversion} — Tab changes mode, arrows choose level, Enter confirms, Esc cancels."
            );
        } else if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.bonus_action_used)
        {
            status.push_str("\nBonus action used this round.");
        } else {
            status.push_str("\nf opens Flexible Casting conversions.");
        }
        Some(status)
    }

    fn spellbook_cast_modes(&self) -> Vec<(Option<ContentId>, Option<u8>)> {
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .copied()
        else {
            return Vec::new();
        };
        if spell.level == 0 {
            return vec![(None, None)];
        }
        let mut modes = Vec::new();
        let pending_spell_reaction = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some());
        if !pending_spell_reaction
            && let Some((resource, cast_level)) =
                self.engine
                    .state()
                    .character
                    .as_ref()
                    .and_then(|character| {
                        self.campaign
                            .as_ref()?
                            .ruleset
                            .catalog
                            .available_free_spell_cast(character, &spell.id)
                    })
        {
            modes.push((Some(resource), Some(cast_level)));
        }
        modes.extend(
            self.spellbook_cast_slot_options()
                .into_iter()
                .map(|level| (None, Some(level))),
        );
        modes
    }

    fn spellbook_character_level(&self) -> u8 {
        self.engine
            .state()
            .character
            .as_ref()
            .map(|character| {
                character
                    .classes
                    .iter()
                    .map(|class| u16::from(class.level))
                    .sum::<u16>()
            })
            .and_then(|level| u8::try_from(level).ok())
            .or_else(|| {
                self.engine
                    .state()
                    .player_character
                    .as_ref()
                    .map(|character| character.level)
            })
            .unwrap_or_default()
    }

    fn learned_spellbook_metamagic(&self) -> Vec<(ContentId, String, String)> {
        let (Some(campaign), Some(character)) = (
            self.campaign.as_ref(),
            self.engine.state().character.as_ref(),
        ) else {
            return Vec::new();
        };
        let [class] = character.classes.as_slice() else {
            return Vec::new();
        };
        let Some(category) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)
            .and_then(|profile| profile.metamagic_category.as_ref())
        else {
            return Vec::new();
        };
        let mut learned = character
            .selections
            .get(category)
            .into_iter()
            .flatten()
            .cloned()
            .collect::<Vec<_>>();
        for feature_id in &character.features {
            let Some(feature) = campaign
                .ruleset
                .catalog
                .features
                .iter()
                .find(|feature| &feature.id == feature_id)
            else {
                continue;
            };
            for effect in &feature.effects {
                if let AtomicEffect::GrantMetamagicOption(option_id) = effect
                    && !learned.contains(option_id)
                {
                    learned.push(option_id.clone());
                }
            }
        }
        campaign
            .ruleset
            .catalog
            .options
            .iter()
            .filter(|option| {
                &option.category == category
                    && option.metamagic.is_some()
                    && learned.contains(&option.id)
            })
            .map(|option| {
                (
                    option.id.clone(),
                    option.title.clone(),
                    option.description.clone(),
                )
            })
            .collect()
    }

    fn toggle_spellbook_metamagic_selection(&mut self) {
        if !self.spellbook_cast_pending {
            return;
        }
        if self.spellbook_metamagic_selection_open {
            self.spellbook_metamagic_selection_open = false;
            self.creation_message = None;
            return;
        }
        let choices = self.learned_spellbook_metamagic();
        if choices.is_empty() {
            self.creation_message = Some(
                "This character has no learned Metamagic options for the staged cast.".to_owned(),
            );
            return;
        }
        self.spellbook_metamagic_cursor = self.spellbook_metamagic_cursor.min(choices.len() - 1);
        self.spellbook_metamagic_selection_open = true;
        self.creation_message = None;
    }

    fn cycle_spellbook_fierce_spell_increase(&mut self) {
        if !self.spellbook_cast_pending || self.spellbook_metamagic_selection_open {
            return;
        }
        let maximum = self.spellbook_fierce_spell_maximum_increase();
        let choices = (0..=maximum)
            .filter(|increase| self.spellbook_cast_preview_with_fierce(*increase).is_ok())
            .collect::<Vec<_>>();
        if choices.len() < 2 {
            self.creation_message = Some(
                "Fierce Spell is unavailable for this character, spell, or cast level.".to_owned(),
            );
            return;
        }
        let current = choices
            .iter()
            .position(|increase| *increase == self.spellbook_cast_fierce_spell_level_increase)
            .unwrap_or_default();
        self.spellbook_cast_fierce_spell_level_increase = choices[(current + 1) % choices.len()];
        self.creation_message = if self.spellbook_cast_fierce_spell_level_increase == 0 {
            Some("Fierce Spell cleared from this cast.".to_owned())
        } else {
            self.spellbook_cast_fierce_spell_summary()
        };
    }

    fn spellbook_fierce_spell_maximum_increase(&self) -> u8 {
        let Some(character) = self.engine.state().character.as_ref() else {
            return 0;
        };
        let [class] = character.classes.as_slice() else {
            return 0;
        };
        self.campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == class.class_id)
            })
            .and_then(|profile| profile.fierce_spell.as_ref())
            .filter(|feature| class.level >= feature.minimum_class_level)
            .map_or(0, |feature| feature.maximum_level_increase)
    }

    pub(crate) fn spellbook_cast_fierce_spell_available(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_fierce_spell_maximum_increase() > 0
            && self.spellbook_cast_preview_with_fierce(1).is_ok()
    }

    pub(crate) fn spellbook_cast_fierce_spell_summary(&self) -> Option<String> {
        let increase = self.spellbook_cast_fierce_spell_level_increase;
        if increase == 0 {
            return None;
        }
        let character = self.engine.state().character.as_ref()?;
        let [class] = character.classes.as_slice() else {
            return None;
        };
        let feature = self
            .campaign
            .as_ref()?
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)?
            .fierce_spell
            .as_ref()?;
        let cost = increase.checked_mul(feature.sorcery_points_per_level)?;
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!(
            "Fierce Spell: +{increase} spell level ({cost} {unit})"
        ))
    }

    fn cycle_spellbook_resistant_spell_increase(&mut self) {
        if !self.spellbook_cast_pending || self.spellbook_metamagic_selection_open {
            return;
        }
        let maximum = self.spellbook_resistant_spell_maximum_increase();
        let choices = (0..=maximum)
            .filter(|increase| {
                self.spellbook_cast_preview_with_resistant(*increase)
                    .is_ok()
            })
            .collect::<Vec<_>>();
        if choices.len() < 2 {
            self.creation_message =
                Some("Resistant Spell is unavailable for this character or cast level.".to_owned());
            return;
        }
        let current = choices
            .iter()
            .position(|increase| *increase == self.spellbook_cast_resistant_spell_level_increase)
            .unwrap_or_default();
        self.spellbook_cast_resistant_spell_level_increase = choices[(current + 1) % choices.len()];
        self.creation_message = if self.spellbook_cast_resistant_spell_level_increase == 0 {
            Some("Resistant Spell cleared from this cast.".to_owned())
        } else {
            self.spellbook_cast_resistant_spell_summary()
        };
    }

    fn spellbook_resistant_spell_maximum_increase(&self) -> u8 {
        let (Some(campaign), Some(character)) = (
            self.campaign.as_ref(),
            self.engine.state().character.as_ref(),
        ) else {
            return 0;
        };
        campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .ok()
            .flatten()
            .map_or(0, |rules| {
                rules.maximum_resistant_spell_level_increase(
                    self.spellbook_cast_slot,
                    self.spellbook_cast_fierce_spell_level_increase,
                )
            })
    }

    pub(crate) fn spellbook_cast_resistant_spell_available(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_resistant_spell_maximum_increase() > 0
            && self.spellbook_cast_preview_with_resistant(1).is_ok()
    }

    pub(crate) fn spellbook_cast_resistant_spell_summary(&self) -> Option<String> {
        let increase = self.spellbook_cast_resistant_spell_level_increase;
        if increase == 0 {
            return None;
        }
        let (campaign, character) = (
            self.campaign.as_ref()?,
            self.engine.state().character.as_ref()?,
        );
        let rules = campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .ok()??;
        let cost = increase.checked_mul(rules.resistant_spell_sorcery_points_per_level()?)?;
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!(
            "Resistant Spell: +{increase} defensive spell level ({cost} {unit})"
        ))
    }

    pub(crate) fn spellbook_cast_sorcery_point_cost(&self) -> Option<u8> {
        self.spellbook_cast_preview()
            .ok()
            .map(|resolution| resolution.sorcery_points_spent)
            .filter(|cost| *cost > 0)
    }

    fn move_spellbook_metamagic_cursor(&mut self, direction: isize) {
        if !self.spellbook_metamagic_selection_open {
            return;
        }
        let choices = self.learned_spellbook_metamagic();
        if choices.is_empty() {
            return;
        }
        self.spellbook_metamagic_cursor = self
            .spellbook_metamagic_cursor
            .saturating_add_signed(direction)
            .min(choices.len() - 1);
    }

    fn toggle_spellbook_metamagic_choice(&mut self) {
        if !self.spellbook_metamagic_selection_open {
            return;
        }
        let Some((option, _, _)) = self
            .learned_spellbook_metamagic()
            .get(self.spellbook_metamagic_cursor)
            .cloned()
        else {
            self.creation_message = Some("No Metamagic option is selected.".to_owned());
            return;
        };
        if let Some(index) = self
            .spellbook_cast_metamagic_options
            .iter()
            .position(|selected| selected == &option)
        {
            self.spellbook_cast_metamagic_options.remove(index);
        } else if self.spellbook_cast_metamagic_options.len() >= 2 {
            self.creation_message =
                Some("A spell can use at most two Metamagic options.".to_owned());
            return;
        } else {
            self.spellbook_cast_metamagic_options.push(option);
        }
        self.creation_message = self
            .spellbook_cast_preview()
            .err()
            .map(|reason| format!("Metamagic preview: {reason}"));
    }

    pub(crate) fn spellbook_metamagic_selection_text(&self) -> Option<String> {
        if !self.spellbook_metamagic_selection_open {
            return None;
        }
        let choices = self.learned_spellbook_metamagic();
        let mut lines = vec!["Metamagic choices (up to two):".to_owned()];
        for (index, (id, title, description)) in choices.iter().enumerate() {
            let marker = if index == self.spellbook_metamagic_cursor {
                ">"
            } else {
                " "
            };
            let selected = if self.spellbook_cast_metamagic_options.contains(id) {
                "[x]"
            } else {
                "[ ]"
            };
            lines.push(format!("{marker} {selected} {title}: {description}"));
        }
        lines.push(format!(
            "Selected: {}/2. Up/Down moves; Enter toggles; Esc closes.",
            self.spellbook_cast_metamagic_options.len()
        ));
        Some(lines.join("\n"))
    }

    pub(crate) fn spellbook_cast_metamagic_summary(&self) -> Option<String> {
        if self.spellbook_cast_metamagic_options.is_empty() {
            return None;
        }
        let resolution = self.spellbook_cast_preview().ok()?;
        let choices = self.learned_spellbook_metamagic();
        let titles = self
            .spellbook_cast_metamagic_options
            .iter()
            .map(|id| {
                choices
                    .iter()
                    .find(|(choice, _, _)| choice == id)
                    .map_or_else(|| id.to_string(), |(_, title, _)| title.clone())
            })
            .collect::<Vec<_>>()
            .join(", ");
        let (fierce_cost, resistant_cost) = self
            .engine
            .state()
            .character
            .as_ref()
            .and_then(|character| {
                let [class] = character.classes.as_slice() else {
                    return None;
                };
                let profile = self
                    .campaign
                    .as_ref()?
                    .ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == class.class_id)?;
                let fierce_cost = profile.fierce_spell.as_ref().map_or(0, |feature| {
                    self.spellbook_cast_fierce_spell_level_increase
                        .saturating_mul(feature.sorcery_points_per_level)
                });
                let resistant_cost = profile.resistant_spell.as_ref().map_or(0, |feature| {
                    self.spellbook_cast_resistant_spell_level_increase
                        .saturating_mul(feature.sorcery_points_per_level)
                });
                Some((fierce_cost, resistant_cost))
            })
            .unwrap_or_default();
        let cost = resolution
            .sorcery_points_spent
            .saturating_sub(fierce_cost)
            .saturating_sub(resistant_cost);
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!("Metamagic: {titles} ({cost} {unit})"))
    }

    fn spellbook_cast_preview(&self) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_adjustments(
            self.spellbook_cast_fierce_spell_level_increase,
            self.spellbook_cast_resistant_spell_level_increase,
        )
    }

    fn spellbook_cast_preview_with_fierce(
        &self,
        fierce_spell_level_increase: u8,
    ) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_adjustments(
            fierce_spell_level_increase,
            self.spellbook_cast_resistant_spell_level_increase,
        )
    }

    fn spellbook_cast_preview_with_resistant(
        &self,
        resistant_spell_level_increase: u8,
    ) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_adjustments(
            self.spellbook_cast_fierce_spell_level_increase,
            resistant_spell_level_increase,
        )
    }

    fn spellbook_cast_preview_with_adjustments(
        &self,
        fierce_spell_level_increase: u8,
        resistant_spell_level_increase: u8,
    ) -> Result<SpellCastResolution, String> {
        let campaign = self
            .campaign
            .as_ref()
            .ok_or_else(|| "Load a ruleset campaign before casting a spell.".to_owned())?;
        let character = self.engine.state().character.as_ref().ok_or_else(|| {
            "Spell casting requires an installed ruleset-aware character.".to_owned()
        })?;
        let entries = self.spellbook_entries();
        let spell = entries
            .get(self.spellbook_selected)
            .ok_or_else(|| "Select a known spell first.".to_owned())?;
        let rules = campaign
            .ruleset
            .catalog
            .magic_rules_for_character(character)
            .map_err(|error| error.to_string())?
            .unwrap_or_else(|| {
                MagicRules::new(9, SpellPreparation::KnownSpells)
                    .expect("the built-in magic fallback is valid")
            });
        let command = if fierce_spell_level_increase > 0 || resistant_spell_level_increase > 0 {
            MagicCommand::CastSpellWithAdjustments {
                spell: spell.id.clone(),
                slot_level: self.spellbook_cast_slot,
                free_cast_resource: self.spellbook_cast_free_resource.clone(),
                character_level: self.spellbook_character_level(),
                metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                fierce_spell_level_increase,
                resistant_spell_level_increase,
            }
        } else {
            match (
                self.spellbook_cast_free_resource.as_ref(),
                self.spellbook_cast_metamagic_options.is_empty(),
            ) {
                (Some(resource), false) => MagicCommand::CastFreeSpellWithMetamagic {
                    spell: spell.id.clone(),
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                },
                (Some(resource), true) => MagicCommand::CastFreeSpell {
                    spell: spell.id.clone(),
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                },
                (None, false) => MagicCommand::CastSpellWithMetamagic {
                    spell: spell.id.clone(),
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                },
                (None, true) => MagicCommand::CastSpell {
                    spell: spell.id.clone(),
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                },
            }
        };
        let events = rules.handle(
            &character.spellcasting,
            &command,
            &campaign.ruleset.catalog.spells,
        );
        if let [MagicEvent::MagicCommandRejected { reason }] = events.as_slice() {
            return Err(reason.clone());
        }
        events
            .into_iter()
            .find_map(|event| match event {
                MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                _ => None,
            })
            .ok_or_else(|| "The spell did not produce a cast preview.".to_owned())
    }

    fn begin_spellbook_cast(&mut self) {
        if self.flexible_casting_draft.is_some() {
            self.creation_message =
                Some("Finish or cancel the Flexible Casting choice first.".to_owned());
            return;
        }
        if self.spellbook_cast_pending {
            self.creation_message =
                Some("Finish or cancel the staged spell cast first.".to_owned());
            return;
        }
        let Some((spell_id, spell_level, targets, requires_stabilization)) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| {
                (
                    spell.id.clone(),
                    spell.level,
                    spell.casting.targets,
                    spell
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::Stabilize)),
                )
            })
        else {
            self.creation_message = Some("Select a known spell first.".to_owned());
            return;
        };
        if requires_stabilization
            && !self.spellbook_can_target_opponent_at_level(&spell_id, spell_level)
        {
            self.creation_message =
                Some("Anapneo requires a downed living opponent within range.".to_owned());
            return;
        }
        if !targets.allows_player() && !self.spellbook_can_target_opponent_at_level(&spell_id, 9) {
            let range = match targets {
                storyforge_core::SpellTargets::VisibleLivingWithin { feet }
                | storyforge_core::SpellTargets::VisibleBeingWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWearingShoesWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWithinSizeBySlot { feet, .. }
                | storyforge_core::SpellTargets::OpponentWithin { feet }
                | storyforge_core::SpellTargets::VisibleGroundedOpponentAtMostSizeWithin {
                    feet,
                    ..
                }
                | storyforge_core::SpellTargets::BeingOrBeastWithin { feet, .. } => feet,
                storyforge_core::SpellTargets::AnyActor
                | storyforge_core::SpellTargets::SelfOnly => 0,
            };
            self.creation_message = Some(format!(
                "This spell requires a compatible duel opponent within {range} feet."
            ));
            return;
        }
        let Some((resource, slot_level)) = self.spellbook_cast_modes().first().cloned() else {
            self.creation_message =
                Some("No available spell slot or free cast can cast this spell.".to_owned());
            return;
        };
        self.spellbook_cast_free_resource = resource;
        self.spellbook_cast_slot = slot_level;
        if spell_level == 0 {
            self.spellbook_cast_slot = None;
        }
        self.spellbook_cast_target =
            if !targets.allows_player() || self.spellbook_can_target_opponent(&spell_id) {
                CombatTarget::Enemy
            } else {
                CombatTarget::Player
            };
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_pending = true;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_metamagic_cursor = 0;
        self.creation_message = None;
        self.finish_spellbook_cast_setup();
    }

    fn finish_spellbook_cast_setup(&mut self) {
        if self.spellbook_has_held_object_target() {
            let object_target_is_optional = self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution
                    .effects
                    .iter()
                    .any(spell_effect_allows_optional_held_object_target)
            });
            self.spellbook_cast_held_object = if object_target_is_optional {
                None
            } else {
                self.engine
                    .state()
                    .combat
                    .as_ref()
                    .filter(|combat| combat.enemy_held_objects.len() == 1)
                    .and_then(|combat| combat.enemy_held_objects.first())
                    .map(|object| object.id.clone())
            };
        }
        match self.spellbook_cast_preview() {
            Ok(resolution) if resolution.effects.is_empty() => {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.creation_message =
                    Some("This spell has no implemented effect to resolve yet.".to_owned());
            }
            Ok(resolution)
                if !resolution.effects.iter().any(SpellEffect::requires_target)
                    && self.engine.state().combat.is_some() =>
            {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.creation_message =
                    Some("Targetless exploration spells are unavailable during a duel.".to_owned());
            }
            Ok(_) => {}
            Err(reason) => {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.creation_message = Some(reason);
            }
        }
    }

    fn cycle_spellbook_cast_target(&mut self) {
        if self.spellbook_has_held_object_drop() {
            self.cycle_spellbook_drop_direction();
            return;
        }
        if !self.spellbook_can_cycle_cast_target() {
            return;
        }
        self.spellbook_cast_target = match self.spellbook_cast_target {
            CombatTarget::Player => CombatTarget::Enemy,
            CombatTarget::Enemy => CombatTarget::Player,
        };
        self.spellbook_cast_condition = None;
    }

    fn cycle_spellbook_area_center(&mut self) {
        if !self.spellbook_can_cycle_area_center() {
            return;
        }
        let Some(distance_feet) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.setup.opponent.as_ref())
            .map(|opponent| opponent.distance_feet)
        else {
            return;
        };
        let options = (5..distance_feet).step_by(5).collect::<Vec<_>>();
        if options.is_empty() {
            self.creation_message =
                Some("There is no empty 5-foot point between the combatants.".to_owned());
            return;
        }
        self.spellbook_cast_area_center_feet_from_player =
            match self.spellbook_cast_area_center_feet_from_player {
                None => Some(options[0]),
                Some(current) => options
                    .iter()
                    .position(|option| *option == current)
                    .and_then(|index| options.get(index + 1).copied()),
            };
        self.creation_message = None;
    }

    fn cycle_spellbook_condition_cure(&mut self, direction: isize) {
        if !self.spellbook_cast_pending || self.spellbook_metamagic_selection_open {
            return;
        }
        if self.spellbook_has_held_object_target() {
            self.cycle_spellbook_drop_object(direction);
            return;
        }
        let choices = self.spellbook_curable_conditions();
        let choice_count = choices.len() + 1;
        if choice_count <= 1 {
            let is_spell_dispel = self
                .spellbook_cast_preview()
                .ok()
                .is_some_and(|resolution| {
                    resolution
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::DispelSpell { .. }))
                });
            self.creation_message = Some(if is_spell_dispel {
                "No eligible spell effect is active on this target.".to_owned()
            } else {
                "No condition can be cured at this spell level.".to_owned()
            });
            return;
        }
        let current = self
            .spellbook_cast_condition
            .as_ref()
            .and_then(|selected| choices.iter().position(|choice| choice == selected))
            .map_or(0, |index| index + 1);
        let next = if direction < 0 {
            current.checked_sub(1).unwrap_or(choice_count - 1)
        } else {
            (current + 1) % choice_count
        };
        self.spellbook_cast_condition = next
            .checked_sub(1)
            .and_then(|index| choices.get(index).cloned());
        self.creation_message = None;
    }

    fn spellbook_has_held_object_drop(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution
                    .effects
                    .iter()
                    .any(spell_effect_contains_held_object_drop)
            })
    }

    fn spellbook_has_held_object_target(&self) -> bool {
        self.spellbook_cast_pending
            && self.spellbook_cast_preview().is_ok_and(|resolution| {
                resolution
                    .effects
                    .iter()
                    .any(spell_effect_requires_held_object_target)
            })
    }

    fn cycle_spellbook_drop_object(&mut self, direction: isize) {
        let objects = self
            .engine
            .state()
            .combat
            .as_ref()
            .map_or(&[][..], |combat| combat.enemy_held_objects.as_slice());
        if objects.is_empty() {
            self.creation_message = Some(
                if self.spellbook_cast_preview().is_ok_and(|resolution| {
                    resolution
                        .effects
                        .iter()
                        .any(spell_effect_allows_optional_held_object_target)
                }) {
                    "The opponent holds no object to target; Depulso can still target the creature."
                        .to_owned()
                } else {
                    "The opponent is not holding an object to drop.".to_owned()
                },
            );
            return;
        }
        let mut choices = vec![None];
        choices.extend(objects.iter().map(|object| Some(object.id.clone())));
        let current = self
            .spellbook_cast_held_object
            .as_ref()
            .and_then(|selected| {
                choices
                    .iter()
                    .position(|choice| choice.as_ref() == Some(selected))
            })
            .unwrap_or_default();
        let next = if direction < 0 {
            current.checked_sub(1).unwrap_or(choices.len() - 1)
        } else {
            (current + 1) % choices.len()
        };
        self.spellbook_cast_held_object = choices[next].clone();
        self.creation_message = None;
    }

    fn cycle_spellbook_drop_direction(&mut self) {
        use storyforge_core::DuelObjectDirection as Direction;
        const DIRECTIONS: [Option<Direction>; 9] = [
            None,
            Some(Direction::North),
            Some(Direction::NorthEast),
            Some(Direction::East),
            Some(Direction::SouthEast),
            Some(Direction::South),
            Some(Direction::SouthWest),
            Some(Direction::West),
            Some(Direction::NorthWest),
        ];

        if self.spellbook_cast_slot.is_none_or(|level| level <= 2) {
            self.creation_message = Some(
                "A chosen direction is available when casting Expelliarmus at 3rd level or higher."
                    .to_owned(),
            );
            return;
        }
        let current = DIRECTIONS
            .iter()
            .position(|direction| *direction == self.spellbook_cast_drop_direction)
            .unwrap_or_default();
        self.spellbook_cast_drop_direction = DIRECTIONS[(current + 1) % DIRECTIONS.len()];
        self.creation_message = None;
    }

    fn spellbook_curable_conditions(&self) -> Vec<ContentId> {
        let Ok(resolution) = self.spellbook_cast_preview() else {
            return Vec::new();
        };
        let Some(combat) = self.engine.state().combat.as_ref() else {
            return Vec::new();
        };
        let excludes_transfiguration = resolution.effects.iter().find_map(|effect| match effect {
            SpellEffect::DispelSpell {
                excludes_transfiguration,
                ..
            } => Some(*excludes_transfiguration),
            _ => None,
        });
        let catalog = self
            .campaign
            .as_ref()
            .map(|campaign| &campaign.ruleset.catalog);
        let mut choices = Vec::new();
        for active in combat
            .conditions
            .iter()
            .filter(|active| active.target == self.spellbook_cast_target)
        {
            let condition_cure_available = resolution.can_cure_condition(
                self.spellbook_cast_target,
                &active.condition,
                &combat.conditions,
            );
            let dispel_available = excludes_transfiguration.is_some_and(|exclude| {
                active
                    .source_spell_level
                    .is_some_and(|level| (0..=9).contains(&level))
                    && active.source_spell.as_ref().is_some_and(|source_spell| {
                        catalog
                            .and_then(|catalog| {
                                catalog
                                    .spells
                                    .iter()
                                    .find(|spell| spell.id == *source_spell)
                            })
                            .is_some_and(|spell| {
                                !exclude || !spell.school.eq_ignore_ascii_case("transfiguration")
                            })
                    })
            });
            if (condition_cure_available || dispel_available)
                && !choices.contains(&active.condition)
            {
                choices.push(active.condition.clone());
            }
        }
        choices
    }

    pub(crate) fn spellbook_condition_cure_summary(&self) -> Option<String> {
        if !self.spellbook_cast_pending {
            return None;
        }
        let resolution = self.spellbook_cast_preview().ok()?;
        if resolution
            .effects
            .iter()
            .any(spell_effect_requires_held_object_target)
        {
            return Some(self.spellbook_held_object_target_summary(&resolution));
        }
        let has_condition_cure = resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::RemoveOneCondition { .. }));
        let has_spell_dispel = resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::DispelSpell { .. }));
        if !has_condition_cure && !has_spell_dispel {
            return None;
        }
        if self.spellbook_curable_conditions().is_empty() {
            return Some(if has_spell_dispel {
                "No eligible spell effect is active on this target.".to_owned()
            } else {
                "No condition can be cured at this spell level.".to_owned()
            });
        }
        let Some(condition) = self.spellbook_cast_condition.as_ref() else {
            return Some(if has_spell_dispel {
                "No spell effect selected. Use [ or ] to choose one, or let Finite Incantatem choose randomly."
                    .to_owned()
            } else {
                "No condition selected to cure. Use [ or ] to choose one.".to_owned()
            });
        };
        let title = self
            .campaign
            .as_ref()?
            .ruleset
            .catalog
            .conditions
            .iter()
            .find(|definition| definition.id == *condition)
            .map_or_else(
                || condition.to_string(),
                |definition| definition.title.clone(),
            );
        Some(if has_spell_dispel {
            format!("End selected spell effect: {title}. Use [ or ] to change.")
        } else {
            format!("Cure selected: {title}. Use [ or ] to change.")
        })
    }

    fn spellbook_held_object_target_summary(&self, resolution: &SpellCastResolution) -> String {
        let objects = self
            .engine
            .state()
            .combat
            .as_ref()
            .map_or(&[][..], |combat| combat.enemy_held_objects.as_slice());
        let is_drop = resolution
            .effects
            .iter()
            .any(spell_effect_contains_held_object_drop);
        let is_optional_knockback = resolution
            .effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target);
        if objects.is_empty() {
            return if is_drop {
                "The opponent is not holding an object to drop.".to_owned()
            } else if is_optional_knockback {
                "Depulso target: creature (no held object is available).".to_owned()
            } else {
                "The opponent is not holding an object to protect.".to_owned()
            };
        }
        let selected = self
            .spellbook_cast_held_object
            .as_ref()
            .and_then(|id| objects.iter().find(|object| object.id == *id));
        let object_text = selected.map_or_else(
            || {
                if is_optional_knockback {
                    "creature (default); use [ / ] to choose an object".to_owned()
                } else if objects.len() == 1 {
                    objects[0].title.clone()
                } else {
                    "Choose a held object with [ or ]".to_owned()
                }
            },
            |object| object.title.clone(),
        );
        if !is_drop {
            if is_optional_knockback {
                return if selected.is_some() {
                    format!(
                        "Depulso target: {object_text}; Strength +8 vs. holder Strength (Athletics), with Advantage if Medium or smaller. Use [ / ] to choose creature or held object."
                    )
                } else {
                    format!("Depulso target: {object_text}.")
                };
            }
            return format!(
                "Protect: {object_text}; Advantage against nonmagical Disarm for 100 duel rounds. Use [ / ] to choose the object."
            );
        }
        let direction_text = self.spellbook_cast_drop_direction.map_or_else(
            || "random direction (d8)".to_owned(),
            |direction| format!("{direction:?}"),
        );
        if self.spellbook_cast_slot.is_some_and(|level| level >= 3) {
            format!(
                "Drop: {object_text}; {direction_text}. Use [ / ] to choose the object and Tab to change direction."
            )
        } else {
            format!("Drop: {object_text}; {direction_text}.")
        }
    }

    fn spellbook_can_target_opponent(&self, spell_id: &ContentId) -> bool {
        self.spellbook_can_target_opponent_at_level(spell_id, self.spellbook_cast_slot.unwrap_or(0))
    }

    fn spellbook_can_target_opponent_at_level(
        &self,
        spell_id: &ContentId,
        effective_spell_level: u8,
    ) -> bool {
        self.engine
            .spell_target_allows_opponent_at_level(spell_id, effective_spell_level)
    }

    pub(crate) fn spellbook_can_cycle_cast_target(&self) -> bool {
        self.spellbook_cast_targets_actor()
            && self
                .spellbook_entries()
                .get(self.spellbook_selected)
                .is_some_and(|spell| {
                    spell.casting.targets.allows_player()
                        && !spell
                            .effects
                            .iter()
                            .any(|effect| matches!(effect, SpellEffect::Stabilize))
                        && self.spellbook_can_target_opponent(&spell.id)
                })
    }

    pub(crate) fn spellbook_can_cycle_area_center(&self) -> bool {
        self.spellbook_cast_pending
            && self.engine.state().combat.as_ref().is_some_and(|combat| {
                combat
                    .setup
                    .opponent
                    .as_ref()
                    .is_some_and(|opponent| opponent.distance_feet > 5)
            })
            && self
                .spellbook_cast_preview()
                .ok()
                .is_some_and(|resolution| {
                    resolution
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::Area { .. }))
                })
    }

    fn cycle_spellbook_cast_slot(&mut self, direction: isize) {
        if !self.spellbook_cast_pending {
            return;
        }
        let modes = self.spellbook_cast_modes();
        if modes.len() < 2 {
            return;
        }
        let current = modes
            .iter()
            .position(|(resource, slot)| {
                resource == &self.spellbook_cast_free_resource && slot == &self.spellbook_cast_slot
            })
            .unwrap_or_default();
        let next = current
            .saturating_add_signed(direction)
            .min(modes.len() - 1);
        if let Some((resource, slot)) = modes.get(next) {
            self.spellbook_cast_free_resource.clone_from(resource);
            self.spellbook_cast_slot = *slot;
            self.spellbook_cast_resistant_spell_level_increase = 0;
            if slot.is_none_or(|level| level <= 2) {
                self.spellbook_cast_drop_direction = None;
            }
        }
    }

    fn confirm_spellbook_cast(&mut self) {
        if !self.spellbook_cast_pending {
            return;
        }
        let resolving_reaction = self.engine.state().combat.as_ref().is_some_and(|combat| {
            combat.pending_enemy_attack.is_some() || combat.pending_enemy_spell.is_some()
        });
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| spell.id.clone())
        else {
            self.spellbook_cast_pending = false;
            self.spellbook_cast_area_center_feet_from_player = None;
            return;
        };
        let resolution = match self.spellbook_cast_preview() {
            Ok(resolution) if !resolution.effects.is_empty() => resolution,
            Ok(_) => {
                self.creation_message =
                    Some("This spell has no implemented effect to resolve yet.".to_owned());
                return;
            }
            Err(reason) => {
                self.creation_message = Some(reason);
                return;
            }
        };
        let command = self.spellbook_cast_command(spell, &resolution);
        let events = self.engine.dispatch(command);
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            GameEvent::Magic(magic_events) => magic_events.iter().find_map(|magic_event| {
                if let MagicEvent::MagicCommandRejected { reason } = magic_event {
                    Some(reason.clone())
                } else {
                    None
                }
            }),
            _ => None,
        });
        if let Some(reason) = rejection {
            self.creation_message = Some(reason);
            return;
        }
        let cast_resolved = events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(_) => true,
            GameEvent::Magic(magic_events) => magic_events
                .iter()
                .any(|magic_event| matches!(magic_event, MagicEvent::SpellCastResolved { .. })),
            _ => false,
        });
        if !cast_resolved {
            self.creation_message = Some("The spell did not resolve.".to_owned());
            return;
        }
        self.spellbook_cast_pending = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if resolving_reaction
            && self
                .engine
                .state()
                .combat
                .as_ref()
                .is_none_or(|combat| combat.pending_enemy_attack.is_none())
        {
            self.screen = Screen::Story;
            self.select_focus(Focus::Actions);
        }
        self.creation_message = match self.persist_save() {
            Ok(()) => Some(
                if let Some(message) = self.spell_cast_prior_incantato_message(&events) {
                    message
                } else if Self::spell_cast_points_north(&events) {
                    "Your wand points north.".to_owned()
                } else if Self::spell_cast_has_immune_damage(&events) {
                    "Spell cast resolved; the target's immunity prevented damage.".to_owned()
                } else if Self::spell_cast_has_resisted_damage(&events) {
                    "Spell cast resolved; the target's resistance halved damage.".to_owned()
                } else if resolving_reaction {
                    "Reaction spell resolved.".to_owned()
                } else {
                    "Spell cast resolved.".to_owned()
                },
            ),
            Err(error) => Some(format!("Spell cast succeeded, but save failed: {error}")),
        };
    }

    fn spell_cast_points_north(events: &[GameEvent]) -> bool {
        events.iter().any(|event| match event {
            GameEvent::Magic(magic_events) => magic_events.iter().any(|event| {
                matches!(
                    event,
                    MagicEvent::SpellCastResolved { resolution }
                        if resolution.effects.contains(&SpellEffect::PointWandNorth)
                )
            }),
            _ => false,
        })
    }

    fn spell_cast_prior_incantato_message(&self, events: &[GameEvent]) -> Option<String> {
        let reveal = events.iter().find_map(|event| match event {
            GameEvent::Magic(magic_events) => magic_events.iter().find_map(|event| match event {
                MagicEvent::SpellCastResolved { resolution }
                    if resolution.effects.contains(&SpellEffect::PriorIncantato) =>
                {
                    Some(resolution.prior_incantato_reveal.clone())
                }
                _ => None,
            }),
            GameEvent::TargetedSpellCast(cast) => {
                cast.magic_events.iter().find_map(|event| match event {
                    MagicEvent::SpellCastResolved { resolution }
                        if resolution.effects.contains(&SpellEffect::PriorIncantato) =>
                    {
                        Some(resolution.prior_incantato_reveal.clone())
                    }
                    _ => None,
                })
            }
            _ => None,
        })?;

        Some(match reveal {
            Some(spell_id) => {
                let title = self
                    .campaign
                    .as_ref()
                    .and_then(|campaign| {
                        campaign
                            .ruleset
                            .catalog
                            .spells
                            .iter()
                            .find(|spell| spell.id == spell_id)
                    })
                    .map_or_else(|| spell_id.to_string(), |spell| spell.title.clone());
                format!("A ghostly echo reveals {title}.")
            }
            None => "The wand has no prior spell to reveal.".to_owned(),
        })
    }

    fn spell_cast_has_resisted_damage(events: &[GameEvent]) -> bool {
        fn applications_have_resisted_damage(applications: &[SpellEffectApplication]) -> bool {
            applications.iter().any(|application| match application {
                SpellEffectApplication::Damage {
                    damage_resisted, ..
                } => *damage_resisted,
                SpellEffectApplication::RangedSpellAttack { on_hit, .. }
                | SpellEffectApplication::SavingThrow {
                    effects: on_hit, ..
                }
                | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                    effects: on_hit,
                    ..
                } => applications_have_resisted_damage(on_hit),
                SpellEffectApplication::Area { targets, .. } => targets
                    .iter()
                    .any(|target| applications_have_resisted_damage(&target.effects)),
                _ => false,
            })
        }

        events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(cast) => {
                applications_have_resisted_damage(&cast.applications)
            }
            GameEvent::CombatHostileSpellCast(cast) => {
                applications_have_resisted_damage(&cast.applications)
            }
            GameEvent::CombatHostileSpellDeflected(deflection) => {
                applications_have_resisted_damage(&deflection.applications)
            }
            _ => false,
        })
    }

    fn spell_cast_has_immune_damage(events: &[GameEvent]) -> bool {
        fn applications_have_immune_damage(applications: &[SpellEffectApplication]) -> bool {
            applications.iter().any(|application| match application {
                SpellEffectApplication::Damage { damage_immune, .. } => *damage_immune,
                SpellEffectApplication::RangedSpellAttack { on_hit, .. }
                | SpellEffectApplication::SavingThrow {
                    effects: on_hit, ..
                }
                | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
                    effects: on_hit,
                    ..
                } => applications_have_immune_damage(on_hit),
                SpellEffectApplication::Area { targets, .. } => targets
                    .iter()
                    .any(|target| applications_have_immune_damage(&target.effects)),
                _ => false,
            })
        }

        events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(cast) => {
                applications_have_immune_damage(&cast.applications)
            }
            GameEvent::CombatHostileSpellCast(cast) => {
                applications_have_immune_damage(&cast.applications)
            }
            _ => false,
        })
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the command routes keep free casts, targets, Metamagic, and both level adjustments consistent"
    )]
    fn spellbook_cast_command(
        &self,
        spell: ContentId,
        resolution: &SpellCastResolution,
    ) -> GameCommand {
        let metamagic_options = self.spellbook_cast_metamagic_options.clone();
        let has_metamagic = !metamagic_options.is_empty();
        let fierce_spell_level_increase = resolution.fierce_spell_level_increase;
        let resistant_spell_level_increase = resolution.resistant_spell_level_increase;
        let has_condition_selection = resolution.effects.iter().any(|effect| {
            matches!(
                effect,
                SpellEffect::RemoveOneCondition { .. } | SpellEffect::DispelSpell { .. }
            )
        });
        let has_held_object_target = resolution
            .effects
            .iter()
            .any(spell_effect_requires_held_object_target);
        if resolution.effects.iter().any(SpellEffect::requires_target) {
            if let Some(center_feet_from_player) = self.spellbook_cast_area_center_feet_from_player
            {
                return GameCommand::CastSpellAtAreaPoint {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    free_cast_resource: self.spellbook_cast_free_resource.clone(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    center_feet_from_player,
                    metamagic_options,
                    fierce_spell_level_increase,
                    resistant_spell_level_increase,
                    condition_to_remove: self.spellbook_cast_condition.clone(),
                    held_object_target: self.spellbook_cast_held_object.clone(),
                    object_drop_direction: self.spellbook_cast_drop_direction,
                };
            }
            if fierce_spell_level_increase > 0
                || resistant_spell_level_increase > 0
                || has_condition_selection
                || has_held_object_target
            {
                return GameCommand::CastSpellAtTargetWithAdjustments {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    free_cast_resource: self.spellbook_cast_free_resource.clone(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                    fierce_spell_level_increase,
                    resistant_spell_level_increase,
                    condition_to_remove: self.spellbook_cast_condition.clone(),
                    held_object_target: self.spellbook_cast_held_object.clone(),
                    object_drop_direction: self.spellbook_cast_drop_direction,
                };
            }
            match (self.spellbook_cast_free_resource.as_ref(), has_metamagic) {
                (Some(resource), true) => GameCommand::CastFreeSpellAtTargetWithMetamagic {
                    spell,
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                },
                (Some(resource), false) => GameCommand::CastFreeSpellAtTarget {
                    spell,
                    resource: resource.clone(),
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                },
                (None, true) => GameCommand::CastSpellAtTargetWithMetamagic {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                },
                (None, false) => GameCommand::CastSpellAtTarget {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                },
            }
        } else if fierce_spell_level_increase > 0 || resistant_spell_level_increase > 0 {
            GameCommand::Magic(Box::new(MagicCommand::CastSpellWithAdjustments {
                spell,
                slot_level: self.spellbook_cast_slot,
                free_cast_resource: self.spellbook_cast_free_resource.clone(),
                character_level: self.spellbook_character_level(),
                metamagic_options,
                fierce_spell_level_increase,
                resistant_spell_level_increase,
            }))
        } else if let Some(resource) = self.spellbook_cast_free_resource.clone() {
            let command = if has_metamagic {
                MagicCommand::CastFreeSpellWithMetamagic {
                    spell,
                    resource,
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                    metamagic_options,
                }
            } else {
                MagicCommand::CastFreeSpell {
                    spell,
                    resource,
                    cast_level: self.spellbook_cast_slot.unwrap_or_default(),
                    character_level: self.spellbook_character_level(),
                }
            };
            GameCommand::Magic(Box::new(command))
        } else {
            let command = if has_metamagic {
                MagicCommand::CastSpellWithMetamagic {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                    metamagic_options,
                }
            } else {
                MagicCommand::CastSpell {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    character_level: self.spellbook_character_level(),
                }
            };
            GameCommand::Magic(Box::new(command))
        }
    }

    pub(crate) fn spellbook_casting(&self) -> bool {
        self.spellbook_cast_pending
    }

    pub(crate) fn spellbook_cast_target_name(&self) -> String {
        match self.spellbook_cast_target {
            CombatTarget::Player => self
                .engine
                .state()
                .player_character
                .as_ref()
                .map_or_else(|| "You".to_owned(), |character| character.name.clone()),
            CombatTarget::Enemy => self.engine.state().combat.as_ref().map_or_else(
                || "Opponent".to_owned(),
                |combat| combat.setup.enemy_name.clone(),
            ),
        }
    }

    pub(crate) fn spellbook_cast_targets_actor(&self) -> bool {
        self.spellbook_cast_pending
            && self
                .spellbook_cast_preview()
                .is_ok_and(|resolution| resolution.effects.iter().any(SpellEffect::requires_target))
    }

    pub(crate) fn spellbook_cast_preview_text(&self) -> Option<String> {
        if !self.spellbook_cast_pending {
            return None;
        }
        let resolution = match self.spellbook_cast_preview() {
            Ok(resolution) => resolution,
            Err(reason) => return Some(reason),
        };
        let mut preview = Vec::new();
        if resolution.quickened_spell {
            if resolution.quickened_spell_action_cantrip_only {
                preview.push("Casting time: 1 Bonus Action (Quickened Spell).".to_owned());
            } else {
                preview.push(
                    "Casting time: 1 Bonus Action (Quickened Spell; any action spell may follow)."
                        .to_owned(),
                );
            }
        }
        if let Some(target_summary) = self.spellbook_target_size_preview() {
            preview.push(target_summary);
        }
        let ruleset_catalog = self
            .campaign
            .as_ref()
            .map(|campaign| &campaign.ruleset.catalog);
        preview.extend(resolution.effects.iter().map(|effect| {
            ruleset_catalog.map_or_else(
                || spell_effect_preview(effect),
                |catalog| spell_effect_preview_with_catalog(effect, catalog),
            )
        }));
        if let Some(distance_feet) = self.spellbook_drop_distance_preview(&resolution) {
            preview.push(format!("Drop distance at this slot: {distance_feet} feet."));
        }
        Some(preview.join("\n"))
    }

    fn spellbook_drop_distance_preview(
        &self,
        resolution: &storyforge_core::SpellCastResolution,
    ) -> Option<u16> {
        let spell_level = self
            .spellbook_entries()
            .iter()
            .find(|spell| spell.id == resolution.spell)?
            .level;
        let slot_level = resolution.slot_level?;
        let (base_distance_feet, distance_feet_per_slot_above_base) = resolution
            .effects
            .iter()
            .find_map(spell_effect_drop_distance)?;
        let levels_above_base = slot_level.saturating_sub(spell_level);
        base_distance_feet.checked_add(
            distance_feet_per_slot_above_base.checked_mul(u16::from(levels_above_base))?,
        )
    }

    fn spellbook_target_size_preview(&self) -> Option<String> {
        if self.spellbook_cast_target != CombatTarget::Enemy {
            return None;
        }
        let entries = self.spellbook_entries();
        let spell = entries.get(self.spellbook_selected)?;
        let storyforge_core::SpellTargets::VisibleCreatureWithinSizeBySlot { feet, .. } =
            spell.casting.targets
        else {
            return None;
        };
        let maximum_size = spell
            .casting
            .targets
            .maximum_size_at_level(self.spellbook_cast_slot.unwrap_or_default())?;
        Some(format!(
            "Target: visible creature with known size up to {maximum_size:?} within {feet} feet."
        ))
    }

    /// Opens a level-up draft after checking the active class progression.
    fn open_level_up(&mut self) {
        self.level_up = None;
        self.level_up_message = None;
        self.screen = Screen::LevelUp;
        self.select_focus(Focus::Actions);
        match self.create_level_up_workflow() {
            Ok(workflow) => self.level_up = Some(workflow),
            Err(reason) => self.level_up_message = Some(reason),
        }
    }

    fn create_level_up_workflow(&self) -> std::result::Result<LevelUpWorkflow, String> {
        let campaign = self
            .campaign
            .as_ref()
            .ok_or_else(|| "Load a ruleset campaign before leveling up.".to_owned())?;
        let character = self.engine.state().character.as_ref().ok_or_else(|| {
            "Level-up requires a ruleset-aware character. Complete character creation first."
                .to_owned()
        })?;
        if character.classes.len() != 1 {
            return Err("Level-up currently supports a character with one class.".to_owned());
        }

        let class = &character.classes[0];
        let Some(profile) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)
        else {
            return Err(format!(
                "Class `{}` has no configured spell progression.",
                class.class_id
            ));
        };

        let (previous_row, next_row, next_level) =
            Self::next_level_progression(profile, &class.class_id, class.level)?;
        campaign
            .ruleset
            .catalog
            .experience
            .validate_level_up(character.experience, next_level)?;
        Self::validate_known_spell_totals(character, campaign, previous_row)?;

        let cantrips_required = next_row
            .cantrips_known
            .checked_sub(previous_row.cantrips_known)
            .ok_or_else(|| "Cantrip progression cannot decrease.".to_owned())?;
        let spells_required = next_row
            .spells_known
            .checked_sub(previous_row.spells_known)
            .ok_or_else(|| "Known-spell progression cannot decrease.".to_owned())?;
        let metamagic_required = next_row
            .metamagic_options
            .checked_sub(previous_row.metamagic_options)
            .ok_or_else(|| "Metamagic progression cannot decrease.".to_owned())?;
        Self::validate_known_metamagic_options(character, campaign, profile, previous_row)?;
        if metamagic_required > 0 {
            Self::validate_metamagic_choice_category(campaign, profile, next_row)?;
        }
        let maximum_spell_level = next_row
            .slot_maxima
            .iter()
            .rposition(|maximum| *maximum > 0)
            .and_then(|index| u8::try_from(index + 1).ok())
            .unwrap_or(0)
            .min(profile.maximum_spell_level);
        let mut next_level_character = character.clone();
        if let Some(next_class) = next_level_character
            .classes
            .iter_mut()
            .find(|candidate| candidate.class_id == class.class_id)
        {
            next_class.level = next_level;
        }
        let (feature_choices, staged_feature_choices) = Self::stage_level_up_feature_choices(
            &mut next_level_character,
            &next_row.feature_choices,
            &campaign.ruleset.catalog,
        )?;
        let mut workflow = LevelUpWorkflow {
            class_id: class.class_id.clone(),
            previous_level: class.level,
            next_level,
            hit_die: campaign.ruleset.catalog.level_up_hit_die(&class.class_id),
            cantrips_required: usize::from(cantrips_required),
            spells_required: usize::from(spells_required),
            replacements_allowed: usize::from(next_row.spell_replacements_on_level_up),
            metamagic_required: usize::from(metamagic_required),
            feature_choices,
            maximum_spell_level,
            selection: LevelUpSelection {
                class_id: class.class_id.clone(),
                roll_hit_points: false,
                new_cantrips: Vec::new(),
                new_spells: Vec::new(),
                replacements: Vec::new(),
                new_metamagic: Vec::new(),
                new_feature_choices: staged_feature_choices,
            },
            mode: LevelUpMode::Review,
            selected: 0,
            pending_replacement_source: None,
            message: None,
        };
        workflow.mode = Self::level_up_modes_for(&workflow)[0];
        Ok(workflow)
    }

    fn validate_metamagic_choice_category(
        campaign: &LoadedCampaign,
        profile: &ClassMagicProfile,
        next_row: &ClassMagicProgression,
    ) -> std::result::Result<(), String> {
        let category_id = profile.metamagic_category.as_ref().ok_or_else(|| {
            format!(
                "Class `{}` has no Metamagic option category.",
                profile.class_id
            )
        })?;
        let category = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| &category.id == category_id)
            .ok_or_else(|| format!("Metamagic category `{category_id}` is missing."))?;
        let option_count = category
            .options
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if category.kind != CharacterChoiceKind::Metamagic
            || option_count < usize::from(next_row.metamagic_options)
        {
            return Err(format!(
                "Metamagic category `{category_id}` does not have enough distinct choices."
            ));
        }
        Ok(())
    }

    fn stage_level_up_feature_choices(
        character: &mut CharacterAggregate,
        grants: &[LevelUpChoiceGrant],
        catalog: &RulesetCatalog,
    ) -> std::result::Result<StagedFeatureChoices, String> {
        let mut feature_choices = Vec::new();
        let mut staged_feature_choices = std::collections::BTreeMap::new();
        for grant in grants {
            if !grant
                .prerequisites
                .iter()
                .all(|prerequisite| character.satisfies(prerequisite))
            {
                continue;
            }
            let category = catalog
                .creation_categories
                .iter()
                .find(|category| category.id == grant.category)
                .ok_or_else(|| {
                    format!("feature-choice category `{}` is missing.", grant.category)
                })?;
            let known = character
                .selections
                .get(&grant.category)
                .map_or(&[][..], Vec::as_slice);
            let eligible = category
                .options
                .iter()
                .filter_map(|id| {
                    catalog
                        .options
                        .iter()
                        .find(|option| option.id == *id && option.category == grant.category)
                })
                .filter(|option| {
                    !known.contains(&option.id)
                        && option_matches_spell_level(option, grant, character, catalog)
                        && option
                            .prerequisites
                            .iter()
                            .all(|prerequisite| character.satisfies(prerequisite))
                })
                .map(|option| option.id.clone())
                .collect::<Vec<_>>();
            if grant.minimum == grant.maximum && eligible.len() == usize::from(grant.minimum) {
                for option_id in &eligible {
                    let option = catalog
                        .options
                        .iter()
                        .find(|option| option.id == *option_id && option.category == grant.category)
                        .ok_or_else(|| format!("feature choice `{option_id}` is missing."))?;
                    apply_option(character, option, catalog).map_err(|error| error.to_string())?;
                }
                staged_feature_choices.insert(grant.category.clone(), eligible);
            }
            feature_choices.push(grant.clone());
        }
        Ok((feature_choices, staged_feature_choices))
    }

    fn next_level_progression<'a>(
        profile: &'a ClassMagicProfile,
        class_id: &ContentId,
        class_level: u8,
    ) -> std::result::Result<(&'a ClassMagicProgression, &'a ClassMagicProgression, u8), String>
    {
        if profile.class_progression.is_empty() {
            return Err(format!(
                "Class `{class_id}` has no complete level-up progression table."
            ));
        }
        let previous_row = profile.progression_at(class_level).ok_or_else(|| {
            format!("Class `{class_id}` has no progression row for level {class_level}.")
        })?;
        let next_level = class_level
            .checked_add(1)
            .ok_or_else(|| "Class level cannot exceed 255.".to_owned())?;
        let next_row = profile.progression_at(next_level).ok_or_else(|| {
            format!("Class `{class_id}` has no progression row for level {next_level}.")
        })?;
        Ok((previous_row, next_row, next_level))
    }

    fn validate_known_spell_totals(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
        previous_row: &ClassMagicProgression,
    ) -> std::result::Result<(), String> {
        let mut known_cantrips = 0_usize;
        let mut known_spells = 0_usize;
        let bonus_spells = character
            .spellcasting
            .bonus_spells
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        if bonus_spells.len() != character.spellcasting.bonus_spells.len()
            || bonus_spells
                .iter()
                .any(|spell| !character.spellcasting.known_spells.contains(*spell))
        {
            return Err("Bonus spell records must be unique and already known.".to_owned());
        }
        for spell_id in &character.spellcasting.known_spells {
            let Some(spell) = campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| &spell.id == spell_id)
            else {
                return Err(format!(
                    "Known spell `{spell_id}` has no definition in the active ruleset."
                ));
            };
            if bonus_spells.contains(spell_id) {
                continue;
            }
            if spell.level == 0 {
                known_cantrips += 1;
            } else {
                known_spells += 1;
            }
        }
        if known_cantrips != usize::from(previous_row.cantrips_known)
            || known_spells != usize::from(previous_row.spells_known)
        {
            return Err(format!(
                "Known spell totals do not match the level {} table (cantrips {known_cantrips}/{}, spells {known_spells}/{}).",
                previous_row.class_level, previous_row.cantrips_known, previous_row.spells_known
            ));
        }
        Ok(())
    }

    fn validate_known_metamagic_options(
        character: &CharacterAggregate,
        campaign: &LoadedCampaign,
        profile: &ClassMagicProfile,
        previous_row: &ClassMagicProgression,
    ) -> std::result::Result<(), String> {
        let Some(category_id) = profile.metamagic_category.as_ref() else {
            return if previous_row.metamagic_options == 0 {
                Ok(())
            } else {
                Err(format!(
                    "Class `{}` has no Metamagic option category.",
                    profile.class_id
                ))
            };
        };
        let known = character.selections.get(category_id).map_or(0, Vec::len);
        if known != usize::from(previous_row.metamagic_options) {
            return Err(format!(
                "Known Metamagic choices do not match the level {} class table ({known}/{}).",
                previous_row.class_level, previous_row.metamagic_options
            ));
        }
        let Some(category) = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| &category.id == category_id)
        else {
            return Err(format!("Metamagic category `{category_id}` is missing."));
        };
        if category.kind != CharacterChoiceKind::Metamagic {
            return Err(format!(
                "Metamagic category `{category_id}` has the wrong choice kind."
            ));
        }
        if character.selections.get(category_id).is_some_and(|known| {
            known.iter().enumerate().any(|(index, id)| {
                known[..index].contains(id)
                    || !category.options.contains(id)
                    || !campaign
                        .ruleset
                        .catalog
                        .options
                        .iter()
                        .any(|option| &option.id == id && &option.category == category_id)
            })
        }) {
            return Err(format!(
                "Known Metamagic choices contain a duplicate or unavailable option from `{category_id}`."
            ));
        }
        Ok(())
    }

    fn level_up_modes_for(workflow: &LevelUpWorkflow) -> Vec<LevelUpMode> {
        let mut modes = Vec::with_capacity(5 + workflow.feature_choices.len());
        if workflow.cantrips_required > 0 {
            modes.push(LevelUpMode::Cantrips);
        }
        if workflow.spells_required > 0 {
            modes.push(LevelUpMode::Spells);
        }
        if workflow.replacements_allowed > 0 {
            modes.push(LevelUpMode::Replacements);
        }
        if workflow.metamagic_required > 0 {
            modes.push(LevelUpMode::Metamagic);
        }
        modes.extend(
            workflow
                .feature_choices
                .iter()
                .enumerate()
                .map(|(index, _)| LevelUpMode::FeatureChoices(index)),
        );
        modes.push(LevelUpMode::Review);
        modes
    }

    /// Returns the modes configured for the open level-up draft.
    pub(crate) fn level_up_modes(&self) -> Vec<LevelUpMode> {
        self.level_up
            .as_ref()
            .map_or_else(Vec::new, Self::level_up_modes_for)
    }

    /// Returns available spells for the active level-up mode.
    #[must_use]
    pub(crate) fn level_up_candidates(&self) -> Vec<&SpellDefinition> {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return Vec::new();
        };
        if matches!(
            workflow.mode,
            LevelUpMode::Metamagic | LevelUpMode::FeatureChoices(_) | LevelUpMode::Review
        ) {
            return Vec::new();
        }
        let Some(profile) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == workflow.class_id)
        else {
            return Vec::new();
        };
        let granted_spells = profile
            .spell_grants
            .iter()
            .filter(|grant| grant.source == workflow.class_id)
            .flat_map(|grant| grant.spells.iter())
            .collect::<Vec<_>>();
        let mut known_after_replacements = character
            .spellcasting
            .known_spells
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        for replacement in &workflow.selection.replacements {
            known_after_replacements.remove(&replacement.previous);
            known_after_replacements.insert(&replacement.replacement);
        }
        let spells = &campaign.ruleset.catalog.spells;
        let pending_spell = workflow
            .pending_replacement_source
            .as_ref()
            .and_then(|previous| spells.iter().find(|spell| &spell.id == previous));

        spells
            .iter()
            .filter(|spell| match workflow.mode {
                LevelUpMode::Cantrips => {
                    let selected = workflow.selection.new_cantrips.contains(&spell.id);
                    spell.level == 0
                        && granted_spells.contains(&&spell.id)
                        && (selected
                            || (!known_after_replacements.contains(&spell.id)
                                && !workflow.selection.new_spells.contains(&spell.id)))
                }
                LevelUpMode::Spells => {
                    let selected = workflow.selection.new_spells.contains(&spell.id);
                    spell.level > 0
                        && spell.level <= workflow.maximum_spell_level
                        && granted_spells.contains(&&spell.id)
                        && (selected
                            || (!known_after_replacements.contains(&spell.id)
                                && !workflow.selection.new_cantrips.contains(&spell.id)))
                }
                LevelUpMode::Replacements => {
                    if let Some(previous) = pending_spell {
                        profile.allows_replacement_levels(
                            previous.level,
                            spell.level,
                            workflow.maximum_spell_level,
                        ) && granted_spells.contains(&&spell.id)
                            && !workflow.selection.new_spells.contains(&spell.id)
                            && !workflow.selection.new_cantrips.contains(&spell.id)
                            && !workflow
                                .selection
                                .replacements
                                .iter()
                                .any(|replacement| replacement.replacement == spell.id)
                            && !known_after_replacements.contains(&spell.id)
                    } else {
                        workflow.selection.replacements.len() < workflow.replacements_allowed
                            && (spell.level > 0 || profile.allow_cantrip_replacements)
                            && known_after_replacements.contains(&spell.id)
                            && !character.spellcasting.bonus_spells.contains(&spell.id)
                            && !workflow
                                .selection
                                .replacements
                                .iter()
                                .any(|replacement| replacement.previous == spell.id)
                    }
                }
                LevelUpMode::Metamagic | LevelUpMode::FeatureChoices(_) | LevelUpMode::Review => {
                    false
                }
            })
            .collect()
    }

    /// Returns the Metamagic options offered by the active class profile.
    #[must_use]
    pub(crate) fn level_up_metamagic_candidates(&self) -> Vec<&CharacterOptionDefinition> {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return Vec::new();
        };
        if workflow.mode != LevelUpMode::Metamagic {
            return Vec::new();
        }
        let Some(profile) = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == workflow.class_id)
        else {
            return Vec::new();
        };
        let Some(category_id) = profile.metamagic_category.as_ref() else {
            return Vec::new();
        };
        let Some(category) = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| &category.id == category_id)
        else {
            return Vec::new();
        };
        let known = character
            .selections
            .get(category_id)
            .map_or(&[][..], Vec::as_slice);
        category
            .options
            .iter()
            .filter_map(|id| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| &option.id == id && &option.category == category_id)
            })
            .filter(|option| {
                workflow.selection.new_metamagic.contains(&option.id) || !known.contains(&option.id)
            })
            .collect()
    }

    /// Returns available class or school options for the active level-up grant.
    #[must_use]
    pub(crate) fn level_up_feature_choice_candidates(&self) -> Vec<&CharacterOptionDefinition> {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return Vec::new();
        };
        let LevelUpMode::FeatureChoices(index) = workflow.mode else {
            return Vec::new();
        };
        let Some(grant) = workflow.feature_choices.get(index) else {
            return Vec::new();
        };
        let Some(category) = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id == grant.category)
        else {
            return Vec::new();
        };
        let known = character
            .selections
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        let staged = workflow
            .selection
            .new_feature_choices
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        let mut next_level_character = character.clone();
        if let Some(class) = next_level_character.classes.first_mut() {
            class.level = workflow.next_level;
        }
        for previous_grant in workflow.feature_choices.iter().take(index) {
            let Some(selected) = workflow
                .selection
                .new_feature_choices
                .get(&previous_grant.category)
            else {
                continue;
            };
            for option_id in selected {
                let Some(option) = campaign.ruleset.catalog.options.iter().find(|option| {
                    option.id == *option_id && option.category == previous_grant.category
                }) else {
                    continue;
                };
                let _ = apply_option(&mut next_level_character, option, &campaign.ruleset.catalog);
            }
        }

        category
            .options
            .iter()
            .filter_map(|id| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| option.id == *id && option.category == grant.category)
            })
            .filter(|option| {
                staged.contains(&option.id)
                    || (!known.contains(&option.id)
                        && option_matches_spell_level(
                            option,
                            grant,
                            &next_level_character,
                            &campaign.ruleset.catalog,
                        )
                        && option
                            .prerequisites
                            .iter()
                            .all(|predicate| next_level_character.satisfies(predicate)))
            })
            .collect()
    }

    /// Returns the minimum picks required for one grant after prior staged
    /// feature choices have been applied.
    #[must_use]
    pub(crate) fn level_up_feature_choice_minimum(&self, index: usize) -> u8 {
        let (Some(workflow), Some(character), Some(campaign)) = (
            self.level_up.as_ref(),
            self.engine.state().character.as_ref(),
            self.campaign.as_ref(),
        ) else {
            return 0;
        };
        let Some(grant) = workflow.feature_choices.get(index) else {
            return 0;
        };
        let mut next_level_character = character.clone();
        if let Some(class) = next_level_character.classes.first_mut() {
            class.level = workflow.next_level;
        }
        for previous_grant in workflow.feature_choices.iter().take(index) {
            let Some(selected) = workflow
                .selection
                .new_feature_choices
                .get(&previous_grant.category)
            else {
                continue;
            };
            for option_id in selected {
                if let Some(option) = campaign.ruleset.catalog.options.iter().find(|option| {
                    option.id == *option_id && option.category == previous_grant.category
                }) {
                    let _ =
                        apply_option(&mut next_level_character, option, &campaign.ruleset.catalog);
                }
            }
        }
        grant
            .required_when
            .as_ref()
            .filter(|predicate| !next_level_character.satisfies(predicate))
            .map_or(grant.minimum, |_| 0)
    }

    /// Returns whether a spell has already been staged in the active section.
    pub(crate) fn level_up_candidate_selected(&self, spell_id: &ContentId) -> bool {
        let Some(workflow) = self.level_up.as_ref() else {
            return false;
        };
        match workflow.mode {
            LevelUpMode::Cantrips => workflow.selection.new_cantrips.contains(spell_id),
            LevelUpMode::Spells => workflow.selection.new_spells.contains(spell_id),
            LevelUpMode::Replacements => {
                workflow.pending_replacement_source.is_some()
                    && workflow
                        .selection
                        .replacements
                        .iter()
                        .any(|replacement| &replacement.replacement == spell_id)
            }
            LevelUpMode::Metamagic => workflow.selection.new_metamagic.contains(spell_id),
            LevelUpMode::FeatureChoices(index) => workflow
                .feature_choices
                .get(index)
                .and_then(|grant| workflow.selection.new_feature_choices.get(&grant.category))
                .is_some_and(|selected| selected.contains(spell_id)),
            LevelUpMode::Review => false,
        }
    }

    /// Moves the cursor within the currently visible level-up spell choices.
    fn move_level_up_selection(&mut self, direction: isize) {
        let count = match self.level_up.as_ref().map(|workflow| workflow.mode) {
            Some(LevelUpMode::Metamagic) => self.level_up_metamagic_candidates().len(),
            Some(LevelUpMode::FeatureChoices(_)) => self.level_up_feature_choice_candidates().len(),
            Some(_) => self.level_up_candidates().len(),
            None => 0,
        };
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        if count == 0 {
            workflow.selected = 0;
        } else {
            workflow.selected = workflow
                .selected
                .saturating_add_signed(direction)
                .min(count - 1);
        }
    }

    /// Cycles between new spells, replacements, and the review pane.
    fn cycle_level_up_mode(&mut self) {
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        let modes = Self::level_up_modes_for(workflow);
        let current = modes
            .iter()
            .position(|mode| *mode == workflow.mode)
            .unwrap_or(0);
        workflow.mode = modes[(current + 1) % modes.len()];
        workflow.selected = 0;
        workflow.message = None;
    }

    /// Adds or removes the highlighted choice from the current draft section.
    fn confirm_level_up_selection(&mut self) {
        match self.level_up.as_ref().map(|workflow| workflow.mode) {
            Some(LevelUpMode::Review) => self.dispatch_level_up(),
            Some(mode) => self.toggle_level_up_selection(mode),
            None => {}
        }
    }

    fn toggle_level_up_selection(&mut self, mode: LevelUpMode) {
        let selected_index = self
            .level_up
            .as_ref()
            .map_or(0, |workflow| workflow.selected);
        let selected_id = match mode {
            LevelUpMode::Metamagic => self
                .level_up_metamagic_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            LevelUpMode::FeatureChoices(_) => self
                .level_up_feature_choice_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            _ => self
                .level_up_candidates()
                .get(selected_index)
                .map(|spell| spell.id.clone()),
        };
        let Some(selected_id) = selected_id else {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(match mode {
                    LevelUpMode::Metamagic => {
                        "No unlearned Metamagic options are available.".to_owned()
                    }
                    LevelUpMode::FeatureChoices(_) => {
                        "No eligible class or school options are available.".to_owned()
                    }
                    _ => "No eligible spells are available in this section.".to_owned(),
                });
            }
            return;
        };
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        workflow.message = None;
        match mode {
            LevelUpMode::Cantrips => {
                if let Some(index) = workflow
                    .selection
                    .new_cantrips
                    .iter()
                    .position(|selected| selected == &selected_id)
                {
                    workflow.selection.new_cantrips.remove(index);
                } else if workflow.selection.new_cantrips.len() < workflow.cantrips_required {
                    workflow.selection.new_cantrips.push(selected_id);
                } else {
                    workflow.message = Some(format!(
                        "Choose exactly {} new cantrip(s).",
                        workflow.cantrips_required
                    ));
                }
            }
            LevelUpMode::Spells => {
                if let Some(index) = workflow
                    .selection
                    .new_spells
                    .iter()
                    .position(|selected| selected == &selected_id)
                {
                    workflow.selection.new_spells.remove(index);
                } else if workflow.selection.new_spells.len() < workflow.spells_required {
                    workflow.selection.new_spells.push(selected_id);
                } else {
                    workflow.message = Some(format!(
                        "Choose exactly {} new leveled spell(s).",
                        workflow.spells_required
                    ));
                }
            }
            LevelUpMode::Replacements => {
                if workflow.pending_replacement_source.is_none() {
                    workflow.pending_replacement_source = Some(selected_id);
                } else if workflow.selection.replacements.len() < workflow.replacements_allowed
                    && let Some(previous) = workflow.pending_replacement_source.take()
                {
                    workflow
                        .selection
                        .replacements
                        .push(LevelUpSpellReplacement {
                            previous,
                            replacement: selected_id,
                        });
                }
            }
            LevelUpMode::Metamagic => Self::toggle_level_up_metamagic(workflow, selected_id),
            LevelUpMode::FeatureChoices(index) => {
                Self::toggle_level_up_feature_choice(workflow, index, selected_id);
            }
            LevelUpMode::Review => {}
        }
        workflow.selected = 0;
    }

    fn toggle_level_up_metamagic(workflow: &mut LevelUpWorkflow, option_id: ContentId) {
        if let Some(index) = workflow
            .selection
            .new_metamagic
            .iter()
            .position(|selected| selected == &option_id)
        {
            workflow.selection.new_metamagic.remove(index);
        } else if workflow.selection.new_metamagic.len() < workflow.metamagic_required {
            workflow.selection.new_metamagic.push(option_id);
        } else {
            workflow.message = Some(format!(
                "Choose exactly {} new Metamagic option(s).",
                workflow.metamagic_required
            ));
        }
    }

    fn toggle_level_up_feature_choice(
        workflow: &mut LevelUpWorkflow,
        index: usize,
        option_id: ContentId,
    ) {
        let Some(grant) = workflow.feature_choices.get(index) else {
            return;
        };
        let category = grant.category.clone();
        let maximum = usize::from(grant.maximum);
        let selected = workflow
            .selection
            .new_feature_choices
            .entry(category.clone())
            .or_default();
        if let Some(position) = selected.iter().position(|id| id == &option_id) {
            selected.remove(position);
            if selected.is_empty() {
                workflow.selection.new_feature_choices.remove(&category);
            }
        } else if selected.len() < maximum {
            selected.push(option_id);
        } else {
            workflow.message = Some(format!(
                "Choose at most {maximum} option(s) from `{category}`."
            ));
        }
    }

    /// Removes the highlighted new pick or cancels/removes the last replacement.
    fn remove_level_up_selection(&mut self) {
        let selected_index = self
            .level_up
            .as_ref()
            .map_or(0, |workflow| workflow.selected);
        let selected_id = match self.level_up.as_ref().map(|workflow| workflow.mode) {
            Some(LevelUpMode::Metamagic) => self
                .level_up_metamagic_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            Some(LevelUpMode::FeatureChoices(_)) => self
                .level_up_feature_choice_candidates()
                .get(selected_index)
                .map(|option| option.id.clone()),
            Some(_) => self
                .level_up_candidates()
                .get(selected_index)
                .map(|spell| spell.id.clone()),
            None => None,
        };
        let Some(workflow) = self.level_up.as_mut() else {
            return;
        };
        workflow.message = None;
        match workflow.mode {
            LevelUpMode::Cantrips => {
                if let Some(selected_id) = selected_id {
                    workflow
                        .selection
                        .new_cantrips
                        .retain(|spell| spell != &selected_id);
                }
            }
            LevelUpMode::Spells => {
                if let Some(selected_id) = selected_id {
                    workflow
                        .selection
                        .new_spells
                        .retain(|spell| spell != &selected_id);
                }
            }
            LevelUpMode::Replacements => {
                if workflow.pending_replacement_source.take().is_none() {
                    workflow.selection.replacements.pop();
                }
            }
            LevelUpMode::Metamagic => {
                if let Some(selected_id) = selected_id {
                    workflow
                        .selection
                        .new_metamagic
                        .retain(|option| option != &selected_id);
                }
            }
            LevelUpMode::FeatureChoices(index) => {
                if let Some(category) = workflow
                    .feature_choices
                    .get(index)
                    .map(|grant| grant.category.clone())
                    && let Some(selected_id) = selected_id
                {
                    let remove_category = if let Some(selected) =
                        workflow.selection.new_feature_choices.get_mut(&category)
                    {
                        selected.retain(|option| option != &selected_id);
                        selected.is_empty()
                    } else {
                        false
                    };
                    if remove_category {
                        workflow.selection.new_feature_choices.remove(&category);
                    }
                }
            }
            LevelUpMode::Review => {
                workflow.selection.replacements.pop();
                workflow.pending_replacement_source = None;
            }
        }
        workflow.selected = 0;
    }

    /// Applies the staged spell choices through the authoritative core command.
    fn dispatch_level_up(&mut self) {
        let Some(workflow) = self.level_up.as_ref() else {
            return;
        };
        if workflow.pending_replacement_source.is_some() {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(
                    "Choose a replacement spell or press Backspace to cancel this exchange."
                        .to_owned(),
                );
            }
            return;
        }
        if workflow.selection.new_cantrips.len() != workflow.cantrips_required
            || workflow.selection.new_spells.len() != workflow.spells_required
            || workflow.selection.new_metamagic.len() != workflow.metamagic_required
        {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(format!(
                    "Complete the required picks first: cantrips {}/{}, spells {}/{}, Metamagic {}/{}.",
                    workflow.selection.new_cantrips.len(),
                    workflow.cantrips_required,
                    workflow.selection.new_spells.len(),
                    workflow.spells_required,
                    workflow.selection.new_metamagic.len(),
                    workflow.metamagic_required
                ));
            }
            return;
        }
        if let Some((category, minimum, maximum, count)) =
            self.first_incomplete_level_up_feature_choice()
        {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(format!(
                    "Choose {minimum} to {maximum} option(s) from `{category}` before Review."
                ));
                if count < usize::from(minimum) {
                    workflow.mode = LevelUpMode::FeatureChoices(
                        workflow
                            .feature_choices
                            .iter()
                            .position(|candidate| candidate.category == category)
                            .unwrap_or(0),
                    );
                }
            }
            return;
        }

        let selection = workflow.selection.clone();
        let events = self
            .engine
            .dispatch(GameCommand::LevelUp(Box::new(selection)));
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        });
        if let Some(reason) = rejection {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some(format!("Level-up rejected: {reason}"));
            }
            return;
        }
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CharacterLeveledUp { .. }))
        {
            if let Some(workflow) = self.level_up.as_mut() {
                workflow.message = Some("The level-up command produced no change.".to_owned());
            }
            return;
        }

        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.level_up = None;
        self.screen = Screen::Story;
        self.select_focus(Focus::Actions);
        self.creation_message = match self.persist_save() {
            Ok(()) => Some("Class level and progression updated.".to_owned()),
            Err(error) => Some(format!("Level-up succeeded, but save failed: {error}")),
        };
    }

    fn first_incomplete_level_up_feature_choice(&self) -> Option<(ContentId, u8, u8, usize)> {
        let workflow = self.level_up.as_ref()?;
        workflow
            .feature_choices
            .iter()
            .enumerate()
            .find_map(|(index, grant)| {
                let minimum = self.level_up_feature_choice_minimum(index);
                let count = workflow
                    .selection
                    .new_feature_choices
                    .get(&grant.category)
                    .map_or(0, Vec::len);
                (count < usize::from(minimum) || count > usize::from(grant.maximum))
                    .then(|| (grant.category.clone(), minimum, grant.maximum, count))
            })
    }

    /// Moves the map route cursor and keeps it within the available routes.
    fn move_world_route(&mut self, direction: isize) {
        let count = self.available_routes().len();
        if count == 0 {
            self.world_route_selected = 0;
            return;
        }
        self.world_route_selected = self
            .world_route_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Moves the recipe cursor within the current learned recipe list.
    fn move_crafting_selection(&mut self, direction: isize) {
        let count = self.known_crafting_recipes().len();
        if count == 0 {
            self.crafting_selected = 0;
            return;
        }
        self.crafting_selected = self
            .crafting_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Confirms the selected recipe after its live preview has been shown.
    fn confirm_crafting_recipe(&mut self) {
        let Some(recipe) = self
            .known_crafting_recipes()
            .get(self.crafting_selected)
            .map(|recipe| recipe.id.clone())
        else {
            return;
        };
        if self
            .engine
            .crafting_preview(&recipe)
            .is_none_or(|preview| preview.blocked_reason.is_some())
        {
            return;
        }

        let events = self.engine.dispatch(GameCommand::CraftRecipe { recipe });
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if events.iter().any(|event| {
            matches!(
                event,
                GameEvent::Crafting(crafting_event)
                    if matches!(
                        crafting_event.as_ref(),
                        storyforge_core::CraftingEvent::CraftCompleted { .. }
                    )
            )
        }) {
            let _ = self.persist_save();
        }
    }

    /// Starts the highlighted route from the map screen.
    fn start_selected_travel(&mut self) {
        let routes = self.available_routes();
        let Some(route) = routes.get(self.world_route_selected) else {
            return;
        };
        let Some(destination) = self.campaign.as_ref().and_then(|campaign| {
            campaign
                .world
                .locations
                .iter()
                .find(|location| location.id == route.to)
        }) else {
            return;
        };
        let setup = storyforge_core::JourneySetup {
            route_id: route.id.clone(),
            from: route.from.clone(),
            to: route.to.clone(),
            distance: route.distance,
            event_slots: route.event_slots.clone(),
            destination_can_rest: destination.can_rest,
        };
        let events = self.engine.dispatch(GameCommand::StartTravel {
            journey: Box::new(setup),
        });
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            let _ = self.persist_save();
        }
    }

    /// Advances or rests in the world and saves after a successful action.
    fn dispatch_world_command(&mut self, command: GameCommand) {
        let events = self.engine.dispatch(command);
        self.sync_character_from_engine();
        if !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            let _ = self.persist_save();
        }
    }

    fn dispatch_magical_adrenaline(&mut self) {
        let events = self.engine.dispatch(GameCommand::UseMagicalAdrenaline);
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.creation_message = events.iter().find_map(|event| match event {
            GameEvent::MagicalAdrenalineUsed {
                previous_hp,
                current_hp,
                current_hit_dice,
                current_uses,
                ..
            } => Some(format!(
                "Magical Adrenaline restored {} HP; {} Hit Dice and {} uses remain.",
                current_hp.saturating_sub(*previous_hp),
                current_hit_dice.current,
                current_uses.current
            )),
            _ => None,
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(error.to_string());
        }
    }

    /// Runs the application's main loop.
    ///
    /// The loop repeatedly:
    ///
    /// 1. Renders the current UI.
    /// 2. Waits for the next terminal event.
    /// 3. Updates the application state.
    ///
    /// The loop exits once `should_quit` becomes `true`.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if Ratatui cannot draw a frame or if Crossterm
    /// fails while reading terminal input.
    pub fn run(mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let mut dirty = true;
        while !self.should_quit {
            if dirty {
                terminal.draw(|frame| {
                    ui::render(frame, &self);
                })?;
                dirty = false;
            }

            if event::poll(Duration::from_millis(80))? {
                self.handle_event(&event::read()?);
                dirty = true;
            }
            let dice_changed = self.dice_tray.tick();
            dirty |= dice_changed && self.dice_tray.open;
        }

        self.persist_save().map_err(io::Error::other)?;
        Ok(())
    }

    /// Handles a single terminal event.
    ///
    /// Only keyboard events are currently processed. Mouse events, window
    /// resize notifications, and focus events are ignored.
    ///
    /// Window resizing still works because Ratatui provides the current frame
    /// dimensions every time `render()` is called.
    fn handle_event(&mut self, event: &Event) {
        let Event::Key(key) = event else {
            return;
        };

        // Repeated terminal key events must not mutate the draft twice.
        if key.kind != KeyEventKind::Press {
            return;
        }

        // The name is free-form; pronouns are a finite selector so they cannot
        // drift away from the three supported identity values.
        if self.screen == Screen::Creation && self.creation_step_is(CreationStepKind::Identity) {
            match self.identity_field {
                IdentityField::Name => match key.code {
                    KeyCode::Char(character) => {
                        if self.creation.draft.name.chars().count() < 32 {
                            let mut name = self.creation.draft.name.clone();
                            name.push(character);
                            self.dispatch_creation(CreationCommand::EditName { name });
                        }
                        return;
                    }
                    KeyCode::Backspace => {
                        if self.creation.draft.name.is_empty() {
                            self.dispatch_creation(CreationCommand::ClearName);
                        } else {
                            let mut name = self.creation.draft.name.clone();
                            name.pop();
                            if name.is_empty() {
                                self.dispatch_creation(CreationCommand::ClearName);
                            } else {
                                self.dispatch_creation(CreationCommand::EditName { name });
                            }
                        }
                        return;
                    }
                    KeyCode::Tab => {
                        self.identity_field = IdentityField::Pronouns;
                        return;
                    }
                    _ => {}
                },
                IdentityField::Pronouns => match key.code {
                    KeyCode::Up => {
                        self.pronoun_selected = self.pronoun_selected.saturating_sub(1);
                        return;
                    }
                    KeyCode::Down => {
                        self.pronoun_selected = (self.pronoun_selected + 1).min(2);
                        return;
                    }
                    KeyCode::Tab => {
                        self.identity_field = IdentityField::Name;
                        return;
                    }
                    _ => {}
                },
            }
        }

        if self.screen == Screen::Creation
            && self.creation_step_is(CreationStepKind::AbilityScores)
            && matches!(key.code, KeyCode::Char('r' | 'R'))
        {
            self.reroll_selected_score();
            return;
        }

        self.update(UiAction::from(*key));
    }

    /// Moves the selected inventory entry up one row.
    fn move_inventory_up(&mut self) {
        self.inventory_selected = self.inventory_selected.saturating_sub(1);
    }

    /// Moves the selected inventory entry down one row.
    fn move_inventory_down(&mut self) {
        self.inventory_selected = self
            .inventory_selected
            .saturating_add(1)
            .min(self.inventory_entries().len().saturating_sub(1));
    }

    /// Moves the highlighted generated score while assigning digital rolls.
    fn move_ability_pool(&mut self, direction: isize) {
        if self.creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
            if self.creation.draft.ability_generation == Some(AbilityGenerationMethod::PointBuy)
                && let Some(ability) = AbilityScores::abilities().get(self.creation_selected)
            {
                self.dispatch_creation(CreationCommand::AdjustPointBuy {
                    ability: *ability,
                    delta: i8::try_from(direction).unwrap_or_default(),
                });
            }
            return;
        }
        let count = self.creation.ability_rolls.len();
        if count == 0 {
            return;
        }
        self.ability_pool_selected = self
            .ability_pool_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Rerolls the selected digital score only while it is below 8.
    fn reroll_selected_score(&mut self) {
        if self.creation.draft.ability_generation != Some(AbilityGenerationMethod::DigitalRoll) {
            return;
        }
        self.dispatch_creation(CreationCommand::RerollLowScore {
            roll_index: self.ability_pool_selected,
        });
    }

    /// Scrolls the focused text panel up by one line.
    fn scroll_up(&mut self) {
        if let Some(offset) = self.scroll.offset_for(self.focus) {
            *offset = offset.saturating_sub(1);
        }
    }

    /// Scrolls the focused text panel down by one line.
    fn scroll_down(&mut self) {
        if let Some(offset) = self.scroll.offset_for(self.focus) {
            *offset = offset.saturating_add(1);
        }
    }

    /// Applies a semantic UI action to the application state.
    ///
    /// All application navigation flows through this method, giving the project
    /// a single location responsible for mutating UI state.
    #[expect(
        clippy::too_many_lines,
        reason = "centralized UI action routing keeps the keyboard contract auditable"
    )]
    fn update(&mut self, action: UiAction) {
        if self.screen == Screen::LongRest {
            self.update_long_rest(action);
            return;
        }
        match action {
            UiAction::MoveUp
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                self.start_menu_selected = self.start_menu_selected.saturating_sub(1);
            }
            UiAction::MoveDown
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                self.start_menu_selected = self.start_menu_selected.saturating_add(1).min(2);
            }
            UiAction::MoveUp
                if self.screen == Screen::StartMenu
                    && matches!(self.start_menu_page, StartMenuPage::Campaigns(_)) =>
            {
                self.campaign_selected = self.campaign_selected.saturating_sub(1);
            }
            UiAction::MoveDown
                if self.screen == Screen::StartMenu
                    && matches!(self.start_menu_page, StartMenuPage::Campaigns(_)) =>
            {
                self.campaign_selected = self
                    .campaign_selected
                    .saturating_add(1)
                    .min(self.campaign_choices.len().saturating_sub(1));
            }
            UiAction::Confirm
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                match self.start_menu_selected {
                    0 => self.start_menu_page = StartMenuPage::Campaigns(CampaignLaunchMode::New),
                    1 => self.start_menu_page = StartMenuPage::Campaigns(CampaignLaunchMode::Load),
                    _ => self.should_quit = true,
                }
                self.campaign_selected = 0;
                self.creation_message = None;
            }
            UiAction::Confirm
                if self.screen == Screen::StartMenu
                    && let StartMenuPage::Campaigns(mode) = self.start_menu_page =>
            {
                self.confirm_campaign_selection(mode);
            }
            UiAction::Back
                if self.screen == Screen::StartMenu
                    && self.start_menu_page == StartMenuPage::Home =>
            {
                self.should_quit = true;
            }
            UiAction::Back
                if self.screen == Screen::StartMenu
                    && matches!(self.start_menu_page, StartMenuPage::Campaigns(_)) =>
            {
                self.start_menu_page = StartMenuPage::Home;
                self.campaign_selected = 0;
                self.creation_message = None;
            }
            UiAction::Back if self.dice_tray.open => {
                self.dice_tray.open = false;
            }

            UiAction::ToggleDiceTray => {
                self.dice_tray.open = !self.dice_tray.open;
            }

            UiAction::MoveUp if self.dice_tray.open && self.focus == Focus::Quest => {
                self.dice_tray.scroll_up();
            }
            UiAction::MoveDown if self.dice_tray.open && self.focus == Focus::Quest => {
                self.dice_tray.scroll_down();
            }

            UiAction::OpenCharacter | UiAction::OpenJournal if self.screen == Screen::Creation => {}
            UiAction::OpenCharacter => {
                self.character_open = !self.character_open;
                if self.character_open {
                    self.inventory_open = false;
                    self.creation_details_open = false;
                    self.select_focus(Focus::Character);
                } else {
                    self.select_focus(Focus::Story);
                }
            }

            UiAction::OpenJournal => {
                self.screen = Screen::Journal;
                self.select_focus(Focus::Story);
                self.scroll.story = 0;
            }

            UiAction::OpenMap => {
                self.screen = Screen::Map;
                self.select_focus(Focus::Actions);
                self.move_world_route(0);
            }

            UiAction::OpenInventory if self.screen == Screen::Story => {
                self.screen = Screen::Inventory;
                self.character_open = false;
                self.inventory_open = false;
                self.inventory_selected = 0;
                self.creation_message = None;
                self.select_focus(Focus::Inventory);
            }

            UiAction::OpenShop if self.screen == Screen::Story => {
                self.screen = Screen::Shop;
                self.character_open = false;
                self.inventory_open = false;
                self.shop_selected = 0;
                self.shop_quantity = 1;
                self.shop_mode = ShopMode::Buy;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenSpellbook if self.screen == Screen::Story => {
                self.screen = Screen::Spellbook;
                self.character_open = false;
                self.inventory_open = false;
                self.spellbook_selected = 0;
                self.spellbook_cast_pending = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.spellbook_cast_condition = None;
                self.spellbook_cast_held_object = None;
                self.spellbook_cast_drop_direction = None;
                self.spellbook_cast_free_resource = None;
                self.spellbook_cast_slot = None;
                self.spellbook_cast_metamagic_options.clear();
                self.spellbook_cast_fierce_spell_level_increase = 0;
                self.spellbook_cast_resistant_spell_level_increase = 0;
                self.spellbook_metamagic_selection_open = false;
                self.spellbook_metamagic_cursor = 0;
                self.flexible_casting_draft = None;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::CastSpell if self.screen == Screen::Spellbook => {
                self.begin_spellbook_cast();
            }

            UiAction::OpenMetamagicSelection if self.screen == Screen::Spellbook => {
                self.toggle_spellbook_metamagic_selection();
            }

            UiAction::CycleFierceSpellIncrease if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_fierce_spell_increase();
            }

            UiAction::CycleAreaCenter if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_area_center();
            }

            UiAction::CycleConditionCurePrevious if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_condition_cure(-1);
            }

            UiAction::CycleConditionCureNext if self.screen == Screen::Spellbook => {
                self.cycle_spellbook_condition_cure(1);
            }

            UiAction::FlexibleCasting if self.screen == Screen::Spellbook => {
                self.begin_flexible_casting();
            }

            UiAction::OpenLevelUp if self.screen == Screen::Story => self.open_level_up(),

            UiAction::CycleSelectionMode if self.screen == Screen::LevelUp => {
                self.cycle_level_up_mode();
            }

            UiAction::CycleSelectionMode
                if self.screen == Screen::Spellbook && self.flexible_casting_draft.is_some() =>
            {
                self.cycle_flexible_casting_mode();
            }

            UiAction::CycleSelectionMode
                if self.screen == Screen::Spellbook
                    && self.spellbook_cast_pending
                    && !self.spellbook_metamagic_selection_open =>
            {
                self.cycle_spellbook_cast_target();
            }

            UiAction::CycleSelectionMode if self.screen == Screen::Shop => {
                self.shop_mode = match self.shop_mode {
                    ShopMode::Buy => ShopMode::Sell,
                    ShopMode::Sell => ShopMode::Buy,
                };
                self.shop_selected = 0;
                self.shop_quantity = 1;
                self.creation_message = None;
            }

            UiAction::OpenInventory | UiAction::ToggleInventory
                if self.screen == Screen::Inventory =>
            {
                self.screen = Screen::Story;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenCrafting if self.screen == Screen::Story => {
                self.screen = Screen::Crafting;
                self.character_open = false;
                self.inventory_open = false;
                self.crafting_selected = 0;
                self.select_focus(Focus::Actions);
            }

            UiAction::AdvanceJourney | UiAction::Rest | UiAction::ShortRest
                if self.screen == Screen::LevelUp => {}

            UiAction::AdvanceJourney => self.dispatch_world_command(GameCommand::AdvanceJourney),

            UiAction::Rest if self.screen == Screen::Spellbook && self.spellbook_cast_pending => {
                self.cycle_spellbook_resistant_spell_increase();
            }

            UiAction::Rest => self.begin_long_rest(),

            UiAction::ShortRest => self.dispatch_world_command(GameCommand::ShortRest),

            UiAction::UseMagicalAdrenaline => self.dispatch_magical_adrenaline(),

            UiAction::OpenHelp => self.screen = Screen::Help,

            UiAction::NextTheme => {
                self.theme_id = self.theme_id.next();
                self.theme = Theme::for_id(self.theme_id);
            }

            UiAction::Back
                if self.screen == Screen::Story
                    && (self.character_open
                        || self.inventory_open
                        || self.creation_details_open) =>
            {
                self.character_open = false;
                self.inventory_open = false;
                self.creation_details_open = false;
                self.select_focus(Focus::Actions);
            }

            UiAction::Back if self.screen == Screen::Creation => {
                if self.dispatch_creation(CreationCommand::GoBack) {
                    self.creation_selected = 0;
                }
            }

            UiAction::Back if self.screen == Screen::LevelUp => {
                self.level_up = None;
                self.level_up_message = None;
                self.screen = Screen::Story;
                self.select_focus(Focus::Actions);
            }

            UiAction::Back
                if self.screen == Screen::Spellbook && self.spellbook_metamagic_selection_open =>
            {
                self.spellbook_metamagic_selection_open = false;
                self.creation_message = None;
            }

            UiAction::Back
                if self.screen == Screen::Spellbook && self.flexible_casting_draft.is_some() =>
            {
                self.flexible_casting_draft = None;
                self.creation_message = None;
            }

            UiAction::Back if self.screen == Screen::Spellbook && self.spellbook_cast_pending => {
                self.spellbook_cast_pending = false;
                self.spellbook_cast_area_center_feet_from_player = None;
                self.spellbook_cast_condition = None;
                self.spellbook_cast_free_resource = None;
                self.spellbook_cast_slot = None;
                self.spellbook_cast_metamagic_options.clear();
                self.spellbook_cast_fierce_spell_level_increase = 0;
                self.spellbook_cast_resistant_spell_level_increase = 0;
                self.spellbook_metamagic_selection_open = false;
                self.creation_message = None;
            }

            UiAction::Back
                if self.screen == Screen::Story
                    && self.engine.state().combat.as_ref().is_some_and(|combat| {
                        combat.pending_enemy_attack.is_some()
                            || combat.pending_enemy_spell.is_some()
                    }) =>
            {
                let pending_spell = self
                    .engine
                    .state()
                    .combat
                    .as_ref()
                    .is_some_and(|combat| combat.pending_enemy_spell.is_some());
                let events = self.engine.dispatch(GameCommand::DeclineCombatReaction);
                if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                    self.creation_message = Some("The reaction could not be declined.".to_owned());
                    return;
                }
                self.record_game_rolls(&events);
                self.sync_character_from_engine();
                self.creation_message = Some(if pending_spell {
                    "The opponent's spell resolves.".to_owned()
                } else {
                    "You take the hit.".to_owned()
                });
                if let Err(error) = self.persist_save() {
                    self.creation_message =
                        Some(format!("The attack resolved, but the save failed: {error}"));
                }
            }

            UiAction::Back if self.screen != Screen::Story => {
                self.screen = Screen::Story;
                self.select_focus(Focus::Actions);
            }

            UiAction::Back | UiAction::Quit => {
                self.should_quit = true;
            }

            UiAction::MoveUp if self.screen == Screen::Creation => self.move_creation_selection(-1),
            UiAction::MoveDown if self.screen == Screen::Creation => {
                self.move_creation_selection(1);
            }

            UiAction::MoveUp if self.screen == Screen::Crafting && self.focus == Focus::Actions => {
                self.move_crafting_selection(-1);
            }
            UiAction::MoveDown
                if self.screen == Screen::Crafting && self.focus == Focus::Actions =>
            {
                self.move_crafting_selection(1);
            }

            UiAction::MoveUp if self.screen == Screen::Map => self.move_world_route(-1),
            UiAction::MoveDown if self.screen == Screen::Map => self.move_world_route(1),

            UiAction::MoveLeft | UiAction::MoveRight if self.screen == Screen::Journal => {
                let tabs = JournalTab::ALL;
                let step = if action == UiAction::MoveRight {
                    1
                } else {
                    tabs.len() - 1
                };
                self.journal_tab = tabs[(self.journal_tab as usize + step) % tabs.len()];
                self.scroll.story = 0;
            }
            UiAction::MoveUp if self.screen == Screen::Journal => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Journal => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }

            UiAction::MoveUp if self.screen == Screen::Inventory => self.move_inventory_up(),
            UiAction::MoveDown if self.screen == Screen::Inventory => self.move_inventory_down(),
            UiAction::MoveLeft
            | UiAction::MoveRight
            | UiAction::FocusNext
            | UiAction::FocusPrevious
                if self.screen == Screen::Inventory => {}

            UiAction::MoveUp | UiAction::MoveLeft
                if self.screen == Screen::Spellbook && self.flexible_casting_draft.is_some() =>
            {
                self.move_flexible_casting_slot(-1);
            }
            UiAction::MoveDown | UiAction::MoveRight
                if self.screen == Screen::Spellbook && self.flexible_casting_draft.is_some() =>
            {
                self.move_flexible_casting_slot(1);
            }
            UiAction::MoveUp | UiAction::MoveLeft
                if self.screen == Screen::Spellbook && self.spellbook_metamagic_selection_open =>
            {
                self.move_spellbook_metamagic_cursor(-1);
            }
            UiAction::MoveDown | UiAction::MoveRight
                if self.screen == Screen::Spellbook && self.spellbook_metamagic_selection_open =>
            {
                self.move_spellbook_metamagic_cursor(1);
            }
            UiAction::MoveUp if self.screen == Screen::Spellbook => {
                self.move_spellbook_selection(-1);
            }
            UiAction::MoveDown if self.screen == Screen::Spellbook => {
                self.move_spellbook_selection(1);
            }
            UiAction::MoveLeft
                if self.screen == Screen::Spellbook
                    && self.spellbook_cast_pending
                    && !self.spellbook_metamagic_selection_open =>
            {
                self.cycle_spellbook_cast_slot(-1);
            }
            UiAction::MoveRight
                if self.screen == Screen::Spellbook
                    && self.spellbook_cast_pending
                    && !self.spellbook_metamagic_selection_open =>
            {
                self.cycle_spellbook_cast_slot(1);
            }
            UiAction::MoveUp if self.screen == Screen::LevelUp => {
                self.move_level_up_selection(-1);
            }
            UiAction::MoveDown if self.screen == Screen::LevelUp => {
                self.move_level_up_selection(1);
            }
            UiAction::MoveLeft | UiAction::MoveRight if self.screen == Screen::LevelUp => {
                if let Some(workflow) = self.level_up.as_mut()
                    && workflow.mode == LevelUpMode::Review
                    && workflow.hit_die.is_some()
                {
                    workflow.selection.roll_hit_points = !workflow.selection.roll_hit_points;
                }
            }

            UiAction::MoveUp if self.screen == Screen::Shop => self.move_shop_selection(-1),
            UiAction::MoveDown if self.screen == Screen::Shop => self.move_shop_selection(1),
            UiAction::MoveLeft if self.screen == Screen::Shop => self.adjust_shop_quantity(-1),
            UiAction::MoveRight if self.screen == Screen::Shop => self.adjust_shop_quantity(1),

            // Inventory grid movement has priority when the inventory panel is focused.
            UiAction::MoveUp if self.focus == Focus::Inventory => self.move_inventory_up(),
            UiAction::MoveDown if self.focus == Focus::Inventory => self.move_inventory_down(),
            UiAction::MoveLeft | UiAction::MoveRight if self.focus == Focus::Inventory => {
                self.select_focus(Focus::Actions);
            }

            UiAction::MoveLeft
                if self.screen == Screen::Creation
                    && self.creation_step_is(CreationStepKind::AbilityScores) =>
            {
                self.move_ability_pool(-1);
            }
            UiAction::MoveRight
                if self.screen == Screen::Creation
                    && self.creation_step_is(CreationStepKind::AbilityScores) =>
            {
                self.move_ability_pool(1);
            }

            // When the Actions panel is focused on the Story screen, up/down
            // dispatch the engine choice-selection commands.
            UiAction::MoveUp if self.focus == Focus::Actions && self.screen == Screen::Story => {
                if self.engine.state().combat.is_some() {
                    self.engine.dispatch(GameCommand::SelectPreviousChoice {
                        choice_count: self.combat_action_choice_count(),
                    });
                } else {
                    self.engine.dispatch(GameCommand::SelectPreviousChoice {
                        choice_count: self.visible_choice_count(),
                    });
                }
            }
            UiAction::MoveDown if self.focus == Focus::Actions && self.screen == Screen::Story => {
                if self.engine.state().combat.is_some() {
                    self.engine.dispatch(GameCommand::SelectNextChoice {
                        choice_count: self.combat_action_choice_count(),
                    });
                } else {
                    self.engine.dispatch(GameCommand::SelectNextChoice {
                        choice_count: self.visible_choice_count(),
                    });
                }
            }

            UiAction::Confirm if self.screen == Screen::Story && self.focus == Focus::Actions => {
                self.confirm_story_choice();
            }
            UiAction::Confirm if self.screen == Screen::Map && self.focus == Focus::Actions => {
                self.start_selected_travel();
            }
            UiAction::Confirm
                if self.screen == Screen::Crafting && self.focus == Focus::Actions =>
            {
                self.confirm_crafting_recipe();
            }
            UiAction::Confirm if self.screen == Screen::Inventory => {
                self.activate_inventory_selection();
            }
            UiAction::Confirm if self.screen == Screen::Shop => {
                self.confirm_shop_selection();
            }
            UiAction::Confirm if self.screen == Screen::Spellbook => {
                if self.spellbook_metamagic_selection_open {
                    self.toggle_spellbook_metamagic_choice();
                } else if self.flexible_casting_draft.is_some() {
                    self.confirm_flexible_casting();
                } else if self.spellbook_cast_pending {
                    self.confirm_spellbook_cast();
                } else {
                    self.explain_spell_preparation();
                }
            }
            UiAction::Confirm if self.screen == Screen::LevelUp => {
                self.confirm_level_up_selection();
            }
            UiAction::RemoveSelection if self.screen == Screen::LevelUp => {
                self.remove_level_up_selection();
            }
            UiAction::UnattuneSelectedItem if self.screen == Screen::Inventory => {
                self.unattune_inventory_selection();
            }

            // j/k move focus around the dashboard ring. Left/right fall back to
            // the same focus motion when the focused panel has no horizontal
            // layout, so these arms intentionally share a body.
            UiAction::FocusNext | UiAction::MoveRight => {
                let next = self.next_focus();
                self.select_focus(next);
            }
            UiAction::FocusPrevious | UiAction::MoveLeft => {
                let previous = self.previous_focus();
                self.select_focus(previous);
            }

            // i opens the inventory sidebar and focuses it. Pressing i again
            // closes it and returns focus to the Actions panel.
            UiAction::ToggleInventory if self.screen == Screen::Creation => {
                self.character_open = false;
                self.creation_details_open = !self.creation_details_open;
            }

            UiAction::ToggleInventory => {
                self.character_open = false;
                self.inventory_open = !self.inventory_open;
                if self.inventory_open {
                    self.select_focus(Focus::Inventory);
                } else {
                    self.select_focus(Focus::Actions);
                }
            }

            // Any unhandled movement or confirm/none action does nothing for now.
            // Story scrolling, character sheet paging, and log scrolling now live
            // in `scroll_up`/`scroll_down`.
            UiAction::MoveUp => self.scroll_up(),
            UiAction::MoveDown => self.scroll_down(),
            UiAction::Confirm if self.screen == Screen::Creation => self.confirm_creation(),
            UiAction::OpenCrafting
            | UiAction::Confirm
            | UiAction::OpenInventory
            | UiAction::OpenShop
            | UiAction::OpenSpellbook
            | UiAction::CastSpell
            | UiAction::FlexibleCasting
            | UiAction::OpenMetamagicSelection
            | UiAction::CycleFierceSpellIncrease
            | UiAction::CycleAreaCenter
            | UiAction::CycleConditionCurePrevious
            | UiAction::CycleConditionCureNext
            | UiAction::OpenLevelUp
            | UiAction::CycleSelectionMode
            | UiAction::RemoveSelection
            | UiAction::UnattuneSelectedItem
            | UiAction::None => {}
        }
    }

    /// Returns the selectable data for the active creation stage.
    ///
    /// The catalog is campaign content. A campaign-less app deliberately exposes
    /// no choices, which keeps unit tests free from filesystem fixtures.
    pub(crate) fn creation_options(&self) -> Vec<CreationOptionDefinition> {
        if self.creation.stage == CreationStage::Configured {
            let Some(campaign) = self.campaign.as_ref() else {
                return Vec::new();
            };
            if self.creation_step_is(CreationStepKind::AbilityAdjustments) {
                return campaign
                    .ruleset
                    .catalog
                    .abilities
                    .iter()
                    .map(|ability| CreationOptionDefinition {
                        id: ability.id.clone(),
                        title: ability.title.clone(),
                        description: format!(
                            "Assign a pack-granted increase to {}.",
                            ability.title
                        ),
                        details: Vec::new(),
                    })
                    .collect();
            }
            let Some(CreationStepKind::Category(category_id)) =
                self.configured_creation_step().map(|step| &step.kind)
            else {
                return Vec::new();
            };
            let Some(category) = campaign
                .ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| &category.id == category_id)
            else {
                return Vec::new();
            };
            return category
                .options
                .iter()
                .filter_map(|id| {
                    campaign
                        .ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|option| &option.id == id)
                        .filter(|option| {
                            creation_option_prerequisites_match(
                                &self.creation,
                                option,
                                &campaign.ruleset.catalog.options,
                            )
                        })
                        .map(|option| CreationOptionDefinition {
                            id: option.id.clone(),
                            title: option.title.clone(),
                            description: option.description.clone(),
                            details: option.details.clone(),
                        })
                })
                .collect();
        }
        if let Some(options) = self.ruleset_creation_options() {
            return options;
        }
        let Some(catalog) = self.campaign.as_ref().map(|campaign| &campaign.creation) else {
            return Vec::new();
        };
        match self.creation.stage {
            CreationStage::Background => catalog.backgrounds.clone(),
            CreationStage::Traits => catalog.traits.clone(),
            CreationStage::CastingStyle => catalog.casting_styles.clone(),
            CreationStage::StudyInterest => catalog.study_interests.clone(),
            CreationStage::MarketArrival => catalog.affiliations.clone(),
            CreationStage::EquipmentShop => {
                self.options_for_shop(&catalog.equipment_packages, CreationShopKind::Equipment)
            }
            CreationStage::CompanionShop => {
                self.options_for_shop(&catalog.companions, CreationShopKind::Companion)
            }
            CreationStage::WandShop => {
                let options = self.options_for_shop(&catalog.wands, CreationShopKind::Wand);
                if self.creation.wand_candidates.is_empty() {
                    options
                } else {
                    options
                        .iter()
                        .filter(|wand| self.creation.wand_candidates.contains(&wand.id))
                        .cloned()
                        .collect()
                }
            }
            CreationStage::AbilityScores
            | CreationStage::Identity
            | CreationStage::Review
            | CreationStage::Complete
            | CreationStage::Configured => Vec::new(),
        }
    }

    fn ruleset_creation_options(&self) -> Option<Vec<CreationOptionDefinition>> {
        let campaign = self.campaign.as_ref()?;
        let kind = match self.creation.stage {
            CreationStage::Background if campaign.creation.backgrounds.is_empty() => {
                CharacterChoiceKind::Background
            }
            CreationStage::Traits if campaign.creation.traits.is_empty() => {
                CharacterChoiceKind::Feat
            }
            CreationStage::CastingStyle if campaign.creation.casting_styles.is_empty() => {
                CharacterChoiceKind::Class
            }
            CreationStage::StudyInterest if campaign.creation.study_interests.is_empty() => {
                CharacterChoiceKind::Subclass
            }
            CreationStage::MarketArrival if campaign.creation.affiliations.is_empty() => {
                CharacterChoiceKind::House
            }
            CreationStage::CompanionShop if campaign.creation.companions.is_empty() => {
                CharacterChoiceKind::Familiar
            }
            CreationStage::WandShop if campaign.creation.wands.is_empty() => {
                CharacterChoiceKind::Wand
            }
            _ => return None,
        };
        let category = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == kind)?;
        let mut options = category
            .options
            .iter()
            .filter_map(|id| {
                campaign
                    .ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| &option.id == id)
                    .map(|option| CreationOptionDefinition {
                        id: option.id.clone(),
                        title: option.title.clone(),
                        description: option.description.clone(),
                        details: option.details.clone(),
                    })
            })
            .collect::<Vec<_>>();
        if matches!(
            kind,
            CharacterChoiceKind::Familiar | CharacterChoiceKind::Wand
        ) && let Some(inventory) = self.shop_inventory(match kind {
            CharacterChoiceKind::Familiar => CreationShopKind::Companion,
            CharacterChoiceKind::Wand => CreationShopKind::Wand,
            _ => unreachable!(),
        }) {
            options.retain(|option| inventory.contains(&option.id));
        }
        if kind == CharacterChoiceKind::Wand && !self.creation.wand_candidates.is_empty() {
            options.retain(|option| self.creation.wand_candidates.contains(&option.id));
        }
        (!options.is_empty()).then_some(options)
    }

    /// Returns the active pack-defined creation step.
    pub(crate) fn configured_creation_step(&self) -> Option<&CreationStepDefinition> {
        if self.creation.stage != CreationStage::Configured {
            return None;
        }
        let campaign = self.campaign.as_ref()?;
        let step = campaign
            .ruleset
            .catalog
            .creation_steps
            .get(self.creation.configured_step)?;
        creation_step_is_available(&self.creation, step, &campaign.ruleset.catalog.options)
            .then_some(step)
    }

    /// Returns whether the active legacy or configured step has this behavior.
    pub(crate) fn creation_step_is(&self, kind: CreationStepKind) -> bool {
        if self.creation.stage == CreationStage::Configured {
            return self
                .configured_creation_step()
                .is_some_and(|step| step.kind == kind);
        }
        matches!(
            (self.creation.stage, kind),
            (CreationStage::Identity, CreationStepKind::Identity)
                | (
                    CreationStage::AbilityScores,
                    CreationStepKind::AbilityScores
                )
                | (CreationStage::Review, CreationStepKind::Review)
        )
    }

    /// Returns the pack-defined flexible ability increases active in the draft.
    pub(crate) fn ability_adjustment_grants(&self) -> Vec<AbilityAdjustmentGrant> {
        self.campaign.as_ref().map_or_else(Vec::new, |campaign| {
            ability_adjustment_grants(&self.creation.draft.selections, &campaign.ruleset.catalog)
        })
    }

    /// Returns the first grant that still needs an ability assignment.
    pub(crate) fn active_ability_adjustment_source(&self) -> Option<ContentId> {
        self.ability_adjustment_grants()
            .into_iter()
            .find(|grant| {
                self.creation
                    .draft
                    .ability_adjustments
                    .get(&grant.source)
                    .map_or(0, Vec::len)
                    < usize::from(grant.count)
            })
            .map(|grant| grant.source)
    }

    /// Filters a creation catalog section through the active market inventory.
    fn options_for_shop(
        &self,
        options: &[CreationOptionDefinition],
        kind: CreationShopKind,
    ) -> Vec<CreationOptionDefinition> {
        let Some(inventory) = self.shop_inventory(kind) else {
            return options.to_vec();
        };
        options
            .iter()
            .filter(|option| inventory.contains(&option.id))
            .cloned()
            .collect()
    }

    /// Returns the first market's inventory for a typed shop kind.
    fn shop_inventory(&self, kind: CreationShopKind) -> Option<Vec<ContentId>> {
        self.campaign
            .as_ref()?
            .markets
            .first()?
            .shops
            .iter()
            .find(|shop| shop.kind == kind)
            .map(|shop| shop.inventory.clone())
    }

    /// Applies the bundled house palette after a pack-backed House selection.
    fn apply_house_theme(&mut self, id: &ContentId) {
        let theme_id = match id.as_str() {
            "ww.house.gryffindor" => ThemeId::Lion,
            "ww.house.ravenclaw" => ThemeId::Raven,
            "ww.house.hufflepuff" => ThemeId::Badger,
            "ww.house.slytherin" => ThemeId::Serpent,
            _ => return,
        };
        self.theme_id = theme_id;
        self.theme = Theme::for_id(theme_id);
    }

    /// Builds the catalog membership view consumed by core validation.
    fn creation_catalog_ids(&self) -> CreationCatalogIds {
        let Some(catalog) = self.campaign.as_ref().map(|campaign| &campaign.creation) else {
            return CreationCatalogIds::default();
        };
        let mut ids = CreationCatalogIds {
            backgrounds: catalog
                .backgrounds
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            traits: catalog
                .traits
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            casting_styles: catalog
                .casting_styles
                .iter()
                .enumerate()
                .filter_map(|(index, _)| {
                    [
                        CastingStyle::Willpower,
                        CastingStyle::Technique,
                        CastingStyle::Intellect,
                    ]
                    .get(index)
                    .copied()
                })
                .collect(),
            study_interests: catalog
                .study_interests
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            affiliations: catalog
                .affiliations
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            equipment_packages: self
                .options_for_shop(&catalog.equipment_packages, CreationShopKind::Equipment)
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            companions: self
                .options_for_shop(&catalog.companions, CreationShopKind::Companion)
                .iter()
                .map(|option| option.id.clone())
                .collect(),
            wands: self
                .options_for_shop(&catalog.wands, CreationShopKind::Wand)
                .iter()
                .map(|option| option.id.clone())
                .collect(),
        };
        if let Some(campaign) = self.campaign.as_ref() {
            for category in &campaign.ruleset.catalog.creation_categories {
                for option_id in &category.options {
                    match category.kind {
                        CharacterChoiceKind::Background => ids.backgrounds.push(option_id.clone()),
                        CharacterChoiceKind::Feat => ids.traits.push(option_id.clone()),
                        CharacterChoiceKind::Class => {
                            let title = campaign
                                .ruleset
                                .catalog
                                .options
                                .iter()
                                .find(|option| &option.id == option_id)
                                .map_or("", |option| option.title.as_str());
                            if let Some(style) = [
                                ("Willpower", CastingStyle::Willpower),
                                ("Technique", CastingStyle::Technique),
                                ("Intellect", CastingStyle::Intellect),
                            ]
                            .iter()
                            .find(|(candidate, _)| title.eq_ignore_ascii_case(candidate))
                            .map(|(_, style)| *style)
                            {
                                ids.casting_styles.push(style);
                            }
                        }
                        CharacterChoiceKind::Subclass => {
                            ids.study_interests.push(option_id.clone());
                        }
                        CharacterChoiceKind::House => ids.affiliations.push(option_id.clone()),
                        CharacterChoiceKind::Familiar => ids.companions.push(option_id.clone()),
                        CharacterChoiceKind::Wand => ids.wands.push(option_id.clone()),
                        _ => {}
                    }
                }
            }
        }
        ids
    }

    /// Resolves a creation ID to its campaign-facing display title.
    pub(crate) fn creation_title(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .into_iter()
            .flat_map(|campaign| {
                [
                    &campaign.creation.backgrounds,
                    &campaign.creation.traits,
                    &campaign.creation.casting_styles,
                    &campaign.creation.study_interests,
                    &campaign.creation.affiliations,
                    &campaign.creation.equipment_packages,
                    &campaign.creation.companions,
                    &campaign.creation.wands,
                ]
            })
            .flatten()
            .find(|option| &option.id == id)
            .map_or_else(
                || {
                    self.campaign
                        .as_ref()
                        .and_then(|campaign| {
                            campaign
                                .ruleset
                                .catalog
                                .options
                                .iter()
                                .find(|option| &option.id == id)
                        })
                        .map_or_else(|| id.to_string(), |option| option.title.clone())
                },
                |option| option.title.clone(),
            )
    }

    /// Resolves a creation ID to its campaign-facing mechanical or narrative detail.
    pub(crate) fn creation_description(&self, id: &ContentId) -> String {
        self.campaign
            .as_ref()
            .into_iter()
            .flat_map(|campaign| {
                [
                    &campaign.creation.backgrounds,
                    &campaign.creation.traits,
                    &campaign.creation.casting_styles,
                    &campaign.creation.study_interests,
                    &campaign.creation.affiliations,
                    &campaign.creation.equipment_packages,
                    &campaign.creation.companions,
                    &campaign.creation.wands,
                ]
            })
            .flatten()
            .find(|option| &option.id == id)
            .map_or_else(
                || {
                    self.campaign
                        .as_ref()
                        .and_then(|campaign| {
                            campaign
                                .ruleset
                                .catalog
                                .options
                                .iter()
                                .find(|option| &option.id == id)
                        })
                        .map_or_else(String::new, |option| option.description.clone())
                },
                |option| option.description.clone(),
            )
    }

    /// Turns accepted creation events into compact narrative progress notes.
    fn creation_event_line(event: &CreationEvent) -> Option<&'static str> {
        match event {
            CreationEvent::ConfiguredOptionSelected { .. } => Some("A choice is recorded."),
            CreationEvent::ConfiguredOptionRemoved { .. } => Some("A choice is reconsidered."),
            CreationEvent::PronounsSet { .. } => Some("Your identity is clear."),
            CreationEvent::BackgroundChosen { .. } => Some("You choose where your story began."),
            CreationEvent::TraitAdded { .. } => Some("A trait takes shape."),
            CreationEvent::TraitRemoved { .. } => Some("You reconsider one part of yourself."),
            CreationEvent::CastingStyleChosen { .. } => Some("You find a way to cast."),
            CreationEvent::StudyInterestChosen { .. } => Some("A subject catches your attention."),
            CreationEvent::AffiliationChosen { .. } => {
                Some("You find a first circle at the academy.")
            }
            CreationEvent::EquipmentPackageChosen { .. } => {
                Some("Lantern Row sends you on with supplies.")
            }
            CreationEvent::CompanionInspected { .. } => {
                Some("You take time to meet a possible companion.")
            }
            CreationEvent::CompanionChosen { .. } => Some("A companion chooses to come along."),
            CreationEvent::WandCandidatesRegistered { .. } => {
                Some("The wand trial offers a small set of candidates.")
            }
            CreationEvent::WandChosen { .. } => Some("One wand answers your hand."),
            CreationEvent::AbilityMethodChosen { .. } => {
                Some("Your method for shaping ability is set.")
            }
            CreationEvent::AbilityScoresRolled { .. } => Some("Six scores tumble onto the table."),
            CreationEvent::AbilityScoresConfirmed { .. } => {
                Some("Your abilities are ready for the academy.")
            }
            CreationEvent::AbilityAdjustmentChosen { .. } => {
                Some("An ability grows into its new shape.")
            }
            CreationEvent::AbilityAdjustmentRemoved { .. } => {
                Some("You reconsider where an ability increase belongs.")
            }
            CreationEvent::ConfiguredStepChanged { .. }
            | CreationEvent::DiceRolled { .. }
            | CreationEvent::RolledScoreAssigned { .. }
            | CreationEvent::PointBuyAdjusted { .. }
            | CreationEvent::AbilityScoreRerolled { .. }
            | CreationEvent::StageReverted { .. }
            | CreationEvent::CreationConfirmed
            | CreationEvent::CreationRejected { .. }
            | CreationEvent::NameSet { .. }
            | CreationEvent::NameCleared => None,
            CreationEvent::StageAdvanced { stage } => match stage {
                CreationStage::Background => Some("The first choices are waiting."),
                CreationStage::Traits => Some("Now choose the traits you carry with you."),
                CreationStage::CastingStyle => Some("Find your approach to magic."),
                CreationStage::StudyInterest => Some("Choose what you will study at the academy."),
                CreationStage::MarketArrival => Some("Lantern Row opens its lamps."),
                CreationStage::EquipmentShop => Some("The shops have their doors open."),
                CreationStage::CompanionShop => Some("Something living is waiting to meet you."),
                CreationStage::WandShop => {
                    Some("The quiet bough keeps its best drawers for this moment.")
                }
                CreationStage::AbilityScores => Some("Now shape the abilities you will carry."),
                CreationStage::Review => Some("Your choices are gathered for review."),
                CreationStage::Complete => Some("The academy has a place for you."),
                CreationStage::Configured | CreationStage::Identity => None,
            },
            CreationEvent::CharacterCreated => {
                Some("Your character is ready. The opening scene begins.")
            }
        }
    }

    /// Records command events, applies them, and preserves rejection text for the UI.
    #[allow(clippy::needless_pass_by_value)]
    fn dispatch_creation(&mut self, command: CreationCommand) -> bool {
        let catalog = self.creation_catalog_ids();
        let events = handle_creation_command_with_catalog(
            &self.creation,
            &command,
            catalog.as_core(
                self.campaign
                    .as_ref()
                    .map(|campaign| &campaign.ruleset.catalog),
            ),
        );
        self.record_creation_rolls(&events);
        self.creation_message = events.iter().find_map(|event| match event {
            CreationEvent::CreationRejected { reason } => Some(reason.clone()),
            _ => None,
        });
        let accepted = self.creation_message.is_none();
        apply_creation_events(&mut self.creation, &events);
        self.creation_log.extend(
            events
                .iter()
                .filter_map(Self::creation_event_line)
                .map(str::to_owned),
        );
        accepted
    }

    /// Sends every creation dice event to the shared tray before applying the result.
    fn record_creation_rolls(&mut self, events: &[CreationEvent]) {
        for event in events {
            if let CreationEvent::DiceRolled { roll } = event {
                self.dice_tray.record((**roll).clone());
            }
        }
    }

    /// Advances to the next stage after a completed selection and resets its cursor.
    fn advance_creation(&mut self) {
        if self.dispatch_creation(CreationCommand::AdvanceStage) {
            self.creation_selected = 0;
            if self.creation_step_uses_actions() {
                self.select_focus(Focus::Actions);
            }
        }
    }

    fn creation_step_uses_actions(&self) -> bool {
        if self.creation.stage == CreationStage::Configured {
            return self.configured_creation_step().is_some_and(|step| {
                matches!(
                    step.kind,
                    CreationStepKind::Category(_)
                        | CreationStepKind::AbilityScores
                        | CreationStepKind::AbilityAdjustments
                )
            });
        }
        creation_stage_uses_actions(self.creation.stage)
    }

    /// Generates a stable three-wand trial only when the saved draft has none.
    fn ensure_wand_candidates(&mut self) {
        if self.creation.stage != CreationStage::WandShop {
            return;
        }
        if !self.creation.wand_candidates.is_empty() {
            return;
        }
        // Resolve the visible options through the same campaign/ruleset path as
        // the wand screen. Campaigns may intentionally leave this section empty
        // when their selected ruleset owns the wand definitions.
        let options = self.creation_options();
        let count = options.len().min(3);
        if count == 0 {
            return;
        }
        let start =
            usize::try_from(self.creation.candidate_seed % options.len() as u64).unwrap_or(0);
        let candidates = (0..count)
            .map(|offset| options[(start + offset) % options.len()].id.clone())
            .collect();
        self.dispatch_creation(CreationCommand::RegisterWandCandidates { candidates });
    }

    /// Applies Enter to the active creation control without duplicating core rules.
    #[allow(clippy::too_many_lines)]
    fn confirm_creation(&mut self) {
        if self.creation.stage == CreationStage::Configured {
            self.confirm_configured_creation();
            return;
        }
        match self.creation.stage {
            CreationStage::Configured => unreachable!("configured creation handled above"),
            CreationStage::Identity => {
                let name_ok = self.dispatch_creation(CreationCommand::SetName {
                    name: self.creation.draft.name.clone(),
                });
                let name_message = self.creation_message.clone();
                if name_ok {
                    self.creation_log
                        .push("A name settles onto the page.".to_owned());
                }
                let pronouns = ["he/him", "her/she", "they/them"][self.pronoun_selected];
                let pronouns_ok = self.dispatch_creation(CreationCommand::SetPronouns {
                    pronouns: pronouns.to_owned(),
                });
                if !name_ok {
                    self.creation_message = name_message;
                } else if name_ok && pronouns_ok {
                    self.advance_creation();
                }
            }
            CreationStage::Background => {
                let options = self.creation_options();
                let Some(option) = options.get(self.creation_selected).cloned() else {
                    return;
                };
                if self.dispatch_creation(CreationCommand::ChooseBackground {
                    background: option.id,
                }) {
                    self.advance_creation();
                }
            }
            CreationStage::Traits => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    let accepted = if self.creation.draft.traits.contains(&option.id) {
                        self.dispatch_creation(CreationCommand::RemoveTrait {
                            trait_id: option.id,
                        })
                    } else {
                        self.dispatch_creation(CreationCommand::AddTrait {
                            trait_id: option.id,
                        })
                    };
                    if accepted && self.creation.draft.traits.len() == 2 {
                        self.advance_creation();
                    }
                }
            }
            CreationStage::CastingStyle => {
                let styles = [
                    CastingStyle::Willpower,
                    CastingStyle::Technique,
                    CastingStyle::Intellect,
                ];
                if let Some(style) = styles.get(self.creation_selected).copied()
                    && self.dispatch_creation(CreationCommand::ChooseCastingStyle { style })
                {
                    self.advance_creation();
                }
            }
            CreationStage::StudyInterest => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                    && self.dispatch_creation(CreationCommand::ChooseStudyInterest {
                        interest: option.id,
                    })
                {
                    self.advance_creation();
                }
            }
            CreationStage::MarketArrival => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                    && self.dispatch_creation(CreationCommand::ChooseAffiliation {
                        affiliation: option.id.clone(),
                    })
                {
                    self.apply_house_theme(&option.id);
                    self.advance_creation();
                }
            }
            CreationStage::EquipmentShop => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    self.dispatch_creation(CreationCommand::ChooseEquipmentPackage {
                        package: option.id,
                    });
                    self.advance_creation();
                }
            }
            CreationStage::CompanionShop => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    if self.creation.inspected_companions.contains(&option.id) {
                        if self.dispatch_creation(CreationCommand::ChooseCompanion {
                            companion: option.id,
                        }) {
                            self.advance_creation();
                        }
                    } else {
                        self.dispatch_creation(CreationCommand::InspectCompanion {
                            companion: option.id,
                        });
                    }
                }
            }
            CreationStage::WandShop => {
                self.ensure_wand_candidates();
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                    && self.dispatch_creation(CreationCommand::ChooseWand { wand: option.id })
                {
                    self.advance_creation();
                }
            }
            CreationStage::AbilityScores => self.confirm_ability_scores(),
            CreationStage::Review => {
                if self.dispatch_creation(CreationCommand::ConfirmCharacter)
                    && self.creation.stage == CreationStage::Complete
                {
                    let opening_scene = self.engine.state().active_scene.clone();
                    match complete_character(&self.creation, opening_scene) {
                        Ok(outcome) => {
                            let character = outcome.character;
                            let Some(campaign) = self.campaign.as_ref() else {
                                self.creation_message =
                                    Some("The character ruleset could not be resolved.".to_owned());
                                return;
                            };
                            let aggregate = match CharacterAggregate::from_legacy_with_catalog(
                                &character,
                                campaign.ruleset.manifest.id.clone(),
                                campaign.ruleset.fingerprint.clone(),
                                &campaign.ruleset.catalog,
                            ) {
                                Ok(aggregate) => aggregate,
                                Err(error) => {
                                    self.creation_message = Some(error.to_string());
                                    return;
                                }
                            };
                            let events = self.engine.dispatch(GameCommand::InstallCharacter {
                                character: Box::new(character.clone()),
                            });
                            if events.iter().any(|event| {
                                matches!(event, storyforge_core::GameEvent::CommandRejected { .. })
                            }) {
                                self.creation_message = Some(
                                    "The character could not enter the game state.".to_owned(),
                                );
                            } else {
                                let aggregate_events =
                                    self.engine
                                        .dispatch(GameCommand::InstallCharacterAggregate {
                                            character: Box::new(aggregate),
                                        });
                                if aggregate_events.iter().any(|event| {
                                    matches!(
                                        event,
                                        storyforge_core::GameEvent::CommandRejected { .. }
                                    )
                                }) {
                                    self.creation_message = Some(
                                        "The generic character aggregate could not be installed."
                                            .to_owned(),
                                    );
                                    return;
                                }
                                self.character = Some(character);
                                if let Err(error) = self.persist_save() {
                                    self.creation_message = Some(error.to_string());
                                } else {
                                    self.screen = Screen::Story;
                                    self.select_focus(Focus::Story);
                                }
                            }
                        }
                        Err(error) => self.creation_message = Some(error.to_string()),
                    }
                }
            }
            CreationStage::Complete => {}
        }
    }

    fn confirm_configured_creation(&mut self) {
        let Some(step) = self.configured_creation_step().cloned() else {
            self.creation_message = Some("The configured creation step is missing.".to_owned());
            return;
        };
        match step.kind {
            CreationStepKind::Category(category_id) => {
                let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                else {
                    return;
                };
                let selected = self
                    .creation
                    .draft
                    .selections
                    .get(&category_id)
                    .is_some_and(|selected| selected.contains(&option.id));
                let command = if selected {
                    CreationCommand::RemoveConfiguredOption {
                        category: category_id.clone(),
                        option: option.id.clone(),
                    }
                } else {
                    CreationCommand::ChooseConfiguredOption {
                        category: category_id.clone(),
                        option: option.id.clone(),
                    }
                };
                if !self.dispatch_creation(command) {
                    return;
                }
                let Some((category_kind, category_maximum)) =
                    self.campaign.as_ref().and_then(|campaign| {
                        campaign
                            .ruleset
                            .catalog
                            .creation_categories
                            .iter()
                            .find(|category| category.id == category_id)
                            .map(|category| (category.kind.clone(), category.maximum))
                    })
                else {
                    return;
                };
                if category_kind == CharacterChoiceKind::House && !selected {
                    self.apply_house_theme(&option.id);
                }
                let count = self
                    .creation
                    .draft
                    .selections
                    .get(&category_id)
                    .map_or(0, Vec::len);
                if !selected && count == usize::from(category_maximum) {
                    self.advance_creation();
                }
            }
            CreationStepKind::Identity => {
                let name_ok = self.dispatch_creation(CreationCommand::SetName {
                    name: self.creation.draft.name.clone(),
                });
                let name_message = self.creation_message.clone();
                let pronouns = ["he/him", "she/her", "they/them"][self.pronoun_selected];
                let pronouns_ok = self.dispatch_creation(CreationCommand::SetPronouns {
                    pronouns: pronouns.to_owned(),
                });
                if !name_ok {
                    self.creation_message = name_message;
                } else if pronouns_ok {
                    self.advance_creation();
                }
            }
            CreationStepKind::AbilityScores => self.confirm_ability_scores(),
            CreationStepKind::AbilityAdjustments => {
                let Some(source) = self.active_ability_adjustment_source() else {
                    self.advance_creation();
                    return;
                };
                let Some(option) = self.creation_options().get(self.creation_selected).cloned()
                else {
                    return;
                };
                if self.dispatch_creation(CreationCommand::ChooseAbilityAdjustment {
                    source,
                    ability: option.id,
                }) && self.active_ability_adjustment_source().is_none()
                {
                    self.advance_creation();
                }
            }
            CreationStepKind::Review => self.confirm_configured_character(),
        }
    }

    fn confirm_configured_character(&mut self) {
        if !self.dispatch_creation(CreationCommand::ConfirmCharacter)
            || self.creation.stage != CreationStage::Complete
        {
            return;
        }
        let opening_scene = self.engine.state().active_scene.clone();
        let Some(campaign) = self.campaign.as_ref() else {
            self.creation_message = Some("The character ruleset could not be resolved.".to_owned());
            return;
        };
        let outcome = match complete_configured_character(
            &self.creation,
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
            &campaign.ruleset.catalog,
            &campaign.ruleset.manifest.capabilities,
            opening_scene,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                self.creation_message = Some(error.to_string());
                return;
            }
        };
        let character = outcome.character;
        let events = self.engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(character.clone()),
        });
        if events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            self.creation_message =
                Some("The character could not enter the game state.".to_owned());
            return;
        }
        let aggregate_events = self
            .engine
            .dispatch(GameCommand::InstallCharacterAggregate {
                character: Box::new(outcome.aggregate),
            });
        if aggregate_events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            self.creation_message =
                Some("The generic character aggregate could not be installed.".to_owned());
            return;
        }
        self.character = Some(character);
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(error.to_string());
        } else {
            self.screen = Screen::Story;
            self.select_focus(Focus::Story);
        }
    }

    /// Resolves the currently highlighted visible story choice through the core engine.
    fn confirm_story_choice(&mut self) {
        if self.engine.state().combat.is_some() {
            if self
                .engine
                .state()
                .combat
                .as_ref()
                .is_some_and(|combat| combat.pending_enemy_spell.is_some())
            {
                self.confirm_hostile_spell_reaction();
                return;
            }
            if self
                .engine
                .state()
                .combat
                .as_ref()
                .is_some_and(|combat| combat.pending_enemy_attack.is_some())
            {
                return;
            }
            let actions = self.combat_actions();
            let action = actions[self.engine.state().selected_choice % actions.len()];
            let events = self.engine.dispatch(GameCommand::CombatAction { action });
            self.record_game_rolls(&events);
            self.sync_character_from_engine();
            let _ = self.persist_save();
            return;
        }
        let selected = self.engine.state().selected_choice;
        let Some(choice) = self.visible_choices().get(selected).copied() else {
            return;
        };
        let events = self.engine.dispatch(GameCommand::ChooseSceneChoice {
            choice: Box::new(SceneChoiceSelection {
                choice_id: choice.id.clone(),
                hidden: choice.hidden,
                disabled: choice.disabled,
                condition: choice.condition.clone(),
                target: choice.target.clone(),
                effects: choice.effects.clone(),
                check: choice.check.clone(),
                combat: choice.combat.clone(),
            }),
        });
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if events
            .iter()
            .any(|event| matches!(event, storyforge_core::GameEvent::CommandRejected { .. }))
        {
            return;
        }
        let _ = self.persist_save();
    }

    fn confirm_hostile_spell_reaction(&mut self) {
        let options = self.pending_hostile_spell_options();
        let interruption = self.pending_hostile_spell_interruption_options();
        let selected = self.engine.state().selected_choice;
        let deflection_choices = options.as_ref().map_or(0, |options| {
            options.redirect_targets.len().saturating_add(1)
        });
        let interruption_start = deflection_choices;
        let interruption_end = interruption_start
            + interruption
                .as_ref()
                .map_or(0, |options| options.slot_levels.len());
        let choice_count = interruption_end + 1;
        let choice = selected % choice_count;
        let command = if choice < deflection_choices {
            let redirect_target = choice
                .checked_sub(1)
                .and_then(|index| options.as_ref()?.redirect_targets.get(index).copied());
            GameCommand::DeflectHostileSpell { redirect_target }
        } else if choice < interruption_end {
            let options = interruption
                .as_ref()
                .expect("the choice index is within interruption options");
            GameCommand::CastSpellAtTarget {
                spell: options.spell.clone(),
                slot_level: Some(options.slot_levels[choice - interruption_start]),
                character_level: self.spellbook_character_level(),
                target: CombatTarget::Enemy,
            }
        } else {
            GameCommand::DeclineCombatReaction
        };
        let was_deflection = matches!(&command, GameCommand::DeflectHostileSpell { .. });
        let was_interruption = matches!(&command, GameCommand::CastSpellAtTarget { .. });
        let events = self.engine.dispatch(command);
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = Some(if was_deflection {
            "Spell Deflection resolved.".to_owned()
        } else if was_interruption {
            "Langlock reaction resolved.".to_owned()
        } else {
            "The opponent's spell resolves.".to_owned()
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "The spell reaction resolved, but the save failed: {error}"
            ));
        }
    }

    /// Mirrors authoritative combat HP into the app-level character cache.
    fn sync_character_from_engine(&mut self) {
        if let Some(character) = &self.engine.state().player_character {
            self.character = Some(character.clone());
        }
    }

    /// Sends gameplay dice events to the shared tray after engine resolution.
    fn record_game_rolls(&mut self, events: &[GameEvent]) {
        for event in events {
            match event {
                GameEvent::DiceRolled { roll } => self.dice_tray.record((**roll).clone()),
                GameEvent::Item(item) => {
                    if let ItemEvent::ItemUsed(resolution) = item.as_ref() {
                        self.dice_tray.record(resolution.healing.clone());
                    }
                }
                GameEvent::CharacterLeveledUp {
                    hit_point_roll: Some(roll),
                    ..
                } => {
                    self.dice_tray.record((**roll).clone());
                }
                GameEvent::Crafting(crafting_event) => {
                    if let storyforge_core::CraftingEvent::CraftCompleted {
                        check: Some(check),
                        ..
                    } = crafting_event.as_ref()
                    {
                        self.dice_tray.record(check.dice.clone());
                    }
                }
                _ => {}
            }
        }
    }

    /// Moves a creation-list cursor while keeping it within its current data set.
    fn move_creation_selection(&mut self, direction: isize) {
        self.ensure_wand_candidates();
        let count = self.creation_action_count();
        if count == 0 {
            return;
        }
        self.creation_selected = self
            .creation_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Returns the number of controls in the current creation action list.
    fn creation_action_count(&self) -> usize {
        if self.creation_step_is(CreationStepKind::AbilityScores) {
            if self.creation.draft.ability_generation.is_none() {
                2
            } else if self.creation.draft.ability_scores.is_some() {
                1 + usize::from(self.next_ability_method().is_some())
            } else {
                7 + usize::from(self.next_ability_method().is_some())
            }
        } else {
            self.creation_options().len()
        }
    }

    /// Returns the next allowed method in the alternating four-attempt route.
    pub(crate) fn next_ability_method(&self) -> Option<AbilityGenerationMethod> {
        let current = self.creation.draft.ability_generation?;
        if self.creation.ability_method_history.len() >= 4 {
            return None;
        }
        let next = match current {
            AbilityGenerationMethod::DigitalRoll => AbilityGenerationMethod::PointBuy,
            AbilityGenerationMethod::PointBuy => AbilityGenerationMethod::DigitalRoll,
        };
        (self
            .creation
            .ability_method_history
            .iter()
            .filter(|visited| **visited == next)
            .count()
            < 2)
        .then_some(next)
    }

    /// Chooses a method and rolls immediately when entering a digital attempt.
    fn choose_ability_method(&mut self, method: AbilityGenerationMethod) {
        if self.dispatch_creation(CreationCommand::ChooseAbilityMethod { method })
            && method == AbilityGenerationMethod::DigitalRoll
        {
            self.dispatch_creation(CreationCommand::RollAbilityScores);
            self.ability_pool_selected = 0;
        }
        self.creation_selected = 0;
    }

    /// Applies the controls for the ability-score stage.
    fn confirm_ability_scores(&mut self) {
        let abilities = AbilityScores::abilities();
        if self.creation.draft.ability_generation.is_none() {
            let method = match self.creation_selected {
                0 => AbilityGenerationMethod::DigitalRoll,
                1 => AbilityGenerationMethod::PointBuy,
                _ => return,
            };
            self.choose_ability_method(method);
            return;
        }

        if self.creation.draft.ability_scores.is_some() {
            if self.creation_selected == 0 {
                self.advance_creation();
            } else if self.creation_selected == 1
                && let Some(method) = self.next_ability_method()
            {
                self.choose_ability_method(method);
            }
            return;
        }

        if self.creation_selected == abilities.len() {
            if self.dispatch_creation(CreationCommand::ConfirmAbilityScores) {
                self.creation_selected = 0;
            }
            return;
        }

        if self.creation_selected == abilities.len() + 1 {
            if let Some(method) = self.next_ability_method() {
                self.choose_ability_method(method);
            }
            return;
        }

        let Some(ability) = abilities.get(self.creation_selected).copied() else {
            return;
        };
        if self.creation.draft.ability_generation == Some(AbilityGenerationMethod::DigitalRoll) {
            self.dispatch_creation(CreationCommand::AssignRolledScore {
                ability,
                roll_index: self.ability_pool_selected,
            });
        } else {
            self.creation_message = Some("Use left/right to adjust this score.".to_owned());
        }
    }
    fn next_focus(&self) -> Focus {
        match self.focus {
            Focus::Story => Focus::Actions,
            Focus::Actions => Focus::Character,
            Focus::Character => Focus::Quest,
            Focus::Quest => Focus::Log,
            Focus::Log => {
                if self.inventory_open {
                    Focus::Inventory
                } else {
                    Focus::Story
                }
            }
            Focus::Inventory => Focus::Story,
        }
    }

    /// Returns the previous focusable panel in the dashboard ring.
    fn previous_focus(&self) -> Focus {
        match self.focus {
            Focus::Story => {
                if self.inventory_open {
                    Focus::Inventory
                } else {
                    Focus::Log
                }
            }
            Focus::Actions => Focus::Story,
            Focus::Character => Focus::Actions,
            Focus::Quest => Focus::Character,
            Focus::Log => Focus::Quest,
            Focus::Inventory => Focus::Log,
        }
    }

    /// Changes the active focus and keeps the compact tab in sync.
    ///
    /// Compact mode only shows one detail panel at a time. When the player
    /// moves focus to a detail panel, `selected_tab` should update so the
    /// visible panel matches the focused one.
    fn select_focus(&mut self, focus: Focus) {
        self.focus = focus;
        if let Some(tab) = detail_panel_index(focus) {
            self.selected_tab = tab;
        }
    }

    /// Returns the number of visible choices for the current tab.
    ///
    /// When a campaign is loaded, the count comes from the active scene's
    /// choices. Otherwise no choices are available.
    fn visible_choice_count(&self) -> usize {
        self.visible_choices().len()
    }

    /// Actions shown by the duel and accepted by the selection cursor.
    pub(crate) fn combat_actions(&self) -> Vec<CombatAction> {
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.enemy_hp == 0)
            && self.engine.duel_stabilization_available()
        {
            return vec![CombatAction::AttemptStabilization];
        }
        let mut actions = vec![
            CombatAction::CastCantrip,
            CombatAction::CastLeveledSpell,
            CombatAction::UseItem,
            CombatAction::AttemptEscape,
        ];
        if self.engine.duel_unarmed_strike_available() {
            actions.push(CombatAction::UnarmedStrike);
        }
        if self.engine.duel_charm_action_available() {
            actions.push(CombatAction::UseCharmAction);
        }
        if self.engine.duel_grapple_available() {
            actions.push(CombatAction::Grapple);
        }
        if let Some(combat) = self.engine.state().combat.as_ref() {
            for object_index in 0..combat.enemy_held_objects.len() {
                if let Ok(object_index) = u16::try_from(object_index)
                    && self.engine.duel_disarm_available(object_index)
                {
                    actions.push(CombatAction::Disarm { object_index });
                }
            }
        }
        if self.engine.duel_weapon_strike_available() {
            actions.push(CombatAction::WeaponStrike);
        }
        if self.engine.sustained_spell_action_title().is_some() {
            actions.push(CombatAction::UseSustainedSpell);
        }
        if self.engine.dedication_upkeep_title().is_some() {
            actions.push(CombatAction::MaintainDedication);
        }
        if self.engine.can_release_concentration() {
            actions.push(CombatAction::ReleaseConcentration);
        }
        for action in [CombatAction::MoveCloser, CombatAction::MoveAway] {
            if self.engine.duel_movement_destination(action).is_some() {
                actions.push(action);
            }
        }
        if self.engine.duel_stand_cost().is_some() {
            actions.push(CombatAction::StandUp);
        }
        for (condition_index, _) in self
            .engine
            .player_action_removable_conditions()
            .iter()
            .enumerate()
        {
            if let Ok(condition_index) = u16::try_from(condition_index) {
                actions.push(CombatAction::RemoveActionRemovableCondition { condition_index });
            }
        }
        actions
    }

    pub(crate) fn pending_hostile_spell_options(&self) -> Option<SpellDeflectionOptions> {
        let campaign = self.campaign.as_ref()?;
        spell_deflection_options(self.engine.state(), &campaign.ruleset.catalog)
    }

    pub(crate) fn pending_hostile_spell_interruption_options(
        &self,
    ) -> Option<HostileSpellInterruptionOptions> {
        let campaign = self.campaign.as_ref()?;
        hostile_spell_interruption_options(self.engine.state(), &campaign.ruleset.catalog)
    }

    pub(crate) fn combat_action_choice_count(&self) -> usize {
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some())
        {
            return self
                .pending_hostile_spell_options()
                .as_ref()
                .map_or(0, |options| {
                    options.redirect_targets.len().saturating_add(1)
                })
                + self
                    .pending_hostile_spell_interruption_options()
                    .as_ref()
                    .map_or(0, |options| options.slot_levels.len())
                + 1;
        }
        self.combat_actions().len()
    }

    /// Returns choices whose visibility conditions are satisfied by game state.
    pub(crate) fn visible_choices(&self) -> Vec<&storyforge_content::ChoiceDefinition> {
        let state = self.engine.state();
        self.active_scene().map_or_else(Vec::new, |scene| {
            scene
                .choices
                .iter()
                .filter(|choice| {
                    !choice.hidden
                        && choice
                            .condition
                            .as_ref()
                            .is_none_or(|condition| scene_condition_matches(state, condition))
                })
                .collect()
        })
    }
}

fn shop_entries_for_definition(
    state: &GameState,
    campaign: &LoadedCampaign,
    definition: &storyforge_content::ShopDefinition,
    mode: ShopMode,
    owned_entries: &[InventoryEntry],
) -> Vec<ShopEntry> {
    let Some(runtime_shop) = state.shops.get(&definition.id) else {
        return Vec::new();
    };
    definition
        .products
        .iter()
        .flat_map(|product| {
            let stock = runtime_shop.stock(&product.item).unwrap_or_default();
            match mode {
                ShopMode::Buy => vec![buy_shop_entry(state, campaign, definition, product, stock)],
                ShopMode::Sell => sell_shop_entries(definition, product, stock, owned_entries),
            }
        })
        .collect()
}

fn buy_shop_entry(
    state: &GameState,
    campaign: &LoadedCampaign,
    definition: &storyforge_content::ShopDefinition,
    product: &storyforge_content::ShopProductDefinition,
    stock: u32,
) -> ShopEntry {
    let item = campaign
        .ruleset
        .catalog
        .items
        .iter()
        .find(|item| item.id == product.item);
    let item_title = item.map_or_else(|| product.item.to_string(), |item| item.title.clone());
    let description = item.map_or_else(String::new, |item| item.description.clone());
    let (unit_price, price_error) = match product.modifiers.apply(product.base_unit_price) {
        Ok(price) => (Some(price), None),
        Err(error) => (None, Some(error.to_string())),
    };
    let stack_quantity = state
        .inventory
        .stacks()
        .get(&product.item)
        .copied()
        .unwrap_or_default();
    let unique_quantity = state
        .inventory
        .unique_items()
        .values()
        .filter(|instance| instance.definition_id == product.item)
        .count();
    let owned_quantity =
        stack_quantity.saturating_add(u32::try_from(unique_quantity).unwrap_or(u32::MAX));

    ShopEntry {
        shop_id: definition.id.clone(),
        shop_title: definition.title.clone(),
        item_id: product.item.clone(),
        item_title,
        description,
        stock,
        owned_quantity,
        max_quantity: stock,
        unique_instance: None,
        unit_price,
        modifiers: product.modifiers,
        price_error,
        blocked_reason: (stock == 0).then(|| "Out of stock".to_owned()),
    }
}

fn sell_shop_entries(
    definition: &storyforge_content::ShopDefinition,
    product: &storyforge_content::ShopProductDefinition,
    stock: u32,
    owned_entries: &[InventoryEntry],
) -> Vec<ShopEntry> {
    let Some(buyback) = product.buyback else {
        return Vec::new();
    };
    let (unit_price, price_error) = match buyback.modifiers.apply(buyback.base_unit_price) {
        Ok(price) => (Some(price), None),
        Err(error) => (None, Some(error.to_string())),
    };
    owned_entries
        .iter()
        .filter(|entry| {
            entry.source == InventoryEntrySource::Carried && entry.definition_id == product.item
        })
        .map(|owned| {
            let blocked_reason = if owned.quest_item {
                Some("Quest items cannot be sold".to_owned())
            } else if owned.equipped_slot.is_some() {
                Some("Unequip this item before selling it".to_owned())
            } else if owned.attuned {
                Some("End attunement before selling this item".to_owned())
            } else {
                None
            };
            ShopEntry {
                shop_id: definition.id.clone(),
                shop_title: definition.title.clone(),
                item_id: product.item.clone(),
                item_title: owned.title.clone(),
                description: owned.description.clone(),
                stock,
                owned_quantity: owned.quantity,
                max_quantity: if owned.unique_instance.is_some() {
                    1
                } else {
                    owned.quantity
                },
                unique_instance: owned.unique_instance,
                unit_price,
                modifiers: buyback.modifiers,
                price_error: price_error.clone(),
                blocked_reason,
            }
        })
        .collect()
}

/// Summarizes one declarative spell effect for the cast confirmation screen.
#[expect(
    clippy::too_many_lines,
    reason = "spellbook preview keeps typed effect labels together"
)]
fn spell_effect_preview(effect: &SpellEffect) -> String {
    match effect {
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => damage_spell_effect_preview(dice, damage_type, *double_damage_to_magic_resistance),
        SpellEffect::AddExhaustion { levels, maximum } => {
            format!("Add {levels} exhaustion level(s), maximum {maximum}")
        }
        SpellEffect::CastingAbilityDamage {
            dice,
            damage_type,
            ability_modifier_multiplier,
            double_damage_to_magic_resistance,
        } => format!(
            "{} + {}× spellcasting ability modifier",
            damage_spell_effect_preview(dice, damage_type, *double_damage_to_magic_resistance),
            ability_modifier_multiplier
        ),
        SpellEffect::RangedSpellAttack { on_hit, .. } => format!(
            "Make a ranged spell attack; on hit: {}",
            on_hit
                .iter()
                .map(spell_effect_preview)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        SpellEffect::SavingThrow {
            ability,
            on_success,
            on_failure,
            half_damage_on_success,
            ..
        } => saving_throw_spell_effect_preview(
            ability,
            on_success,
            on_failure,
            *half_damage_on_success,
        ),
        SpellEffect::Area {
            radius_feet,
            push_non_center_on_failure_feet,
            effects,
            ..
        } => area_spell_effect_preview(*radius_feet, *push_non_center_on_failure_feet, effects),
        SpellEffect::HitPointBudgetAreaCondition {
            radius_feet,
            include_caster,
            dice,
            dice_per_slot_above_base,
            condition,
            rounds,
            rounds_per_two_slots_above_base,
        } => {
            let dice = dice_per_slot_above_base.map_or_else(
                || dice_expression(dice),
                |extra| {
                    format!(
                        "{} + {}d{} per slot above base",
                        dice_expression(dice),
                        extra.count,
                        extra.sides
                    )
                },
            );
            let rounds = if *rounds_per_two_slots_above_base == 0 {
                format!("{rounds} round(s)")
            } else {
                format!(
                    "{rounds} round(s), +{rounds_per_two_slots_above_base} per two slot levels above base"
                )
            };
            let caster_scope = if *include_caster {
                "including the caster"
            } else {
                "in front of the caster"
            };
            format!(
                "Roll {dice} as a shared hit-point budget in a {radius_feet}-ft area {caster_scope}, nearest first; apply {condition} for {rounds} when current HP fits. Extra creatures and objects are not modeled"
            )
        }
        SpellEffect::Healing { dice } => format!("Restore {} hit points", dice_expression(dice)),
        SpellEffect::Stabilize => "Stabilize the living target at 0 hit points".to_owned(),
        SpellEffect::CastingAbilityHealing {
            dice,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
            ..
        } => casting_ability_healing_preview(
            dice,
            *ability_modifier_multiplier,
            *target_hp_at_most_percent,
        ),
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            damage_at_target_turn_end,
            target_duration_overrides,
        } => condition_spell_effect_preview(
            condition,
            *rounds,
            ends_on_save.as_ref(),
            *save_timing,
            damage_at_target_turn_end.as_ref(),
            target_duration_overrides,
            false,
        ),
        SpellEffect::ApplyTemporaryExhaustionCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            levels,
            upcast,
        } => {
            let upcast = upcast
                .iter()
                .map(|step| format!("slot {}+: {} level(s)", step.slot_level, step.levels))
                .collect::<Vec<_>>();
            let upcast = if upcast.is_empty() {
                String::new()
            } else {
                format!("; higher slots: {}", upcast.join(", "))
            };
            format!(
                "{}; temporarily impose at least {levels} exhaustion level(s){upcast}; the ending save ignores exhaustion's disadvantage, and exhaustion gained during the curse remains after it ends",
                condition_spell_effect_preview(
                    condition,
                    *rounds,
                    Some(ends_on_save),
                    *save_timing,
                    None,
                    &[],
                    false,
                )
            )
        }
        SpellEffect::ApplyConditionOnSaveFailureBy {
            minimum_failure_by,
            effect,
        } => format!(
            "If the target fails its save by {minimum_failure_by} or more: {}",
            spell_effect_preview(effect)
        ),
        SpellEffect::RemoveCondition { condition } => format!("Remove {condition}"),
        SpellEffect::RemoveOneCondition { .. } => {
            "Optionally remove one eligible condition from the target".to_owned()
        }
        SpellEffect::DispelSpell {
            automatic_spell_level,
            excludes_transfiguration,
            required_school,
            automatic_success_feature,
        } => dispel_spell_effect_preview(
            *automatic_spell_level,
            *excludes_transfiguration,
            required_school.as_deref(),
            automatic_success_feature.is_some(),
        ),
        SpellEffect::DispelSpellsByConditionTag { tag } => {
            format!("Dispel all active spells tagged {tag:?}")
        }
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
            feet_per_spell_level_above_base,
            allow_held_object_target,
            contest_strength_modifier,
        } => {
            let preview = knockback_spell_effect_preview(
                *base_feet,
                *casting_modifier_multiplier,
                *feet_per_spell_level_above_base,
            );
            let preview = contest_strength_modifier.map_or(preview.clone(), |modifier| {
                format!(
                    "{preview}; Strength {modifier:+} contested by the opponent's Strength (Athletics); Advantage if the target is Medium or smaller; a win pushes it, a tie or loss leaves it in place"
                )
            });
            if *allow_held_object_target {
                format!("{preview}; can target a selected opponent-held object")
            } else {
                preview
            }
        }
        SpellEffect::DropHeldObject {
            base_distance_feet,
            distance_feet_per_slot_above_base,
        } => format!(
            "Drop one held object {base_distance_feet} ft away in a random direction; add {distance_feet_per_slot_above_base} ft per slot above the spell's base level"
        ),
        SpellEffect::ProtectHeldObjectAgainstDisarm { rounds } => format!(
            "Protect one held object: its holder has Advantage against nonmagical Disarm for {rounds} duel rounds"
        ),
        SpellEffect::InterruptHostileSpell {
            ability_check_dc_base,
            condition,
            rounds,
        } => format!(
            "Interrupt a verbal spell at or below the slot level; above that, check against DC {ability_check_dc_base} + spell level; apply {condition} for {rounds} round(s) when the source permits"
        ),
        SpellEffect::RestoreResource { resource, amount } => {
            format!("Restore {amount} of {resource}")
        }
        SpellEffect::SceneFlag { key, value, add } => {
            if *add {
                format!("Add {value} to story flag `{key}`")
            } else {
                format!("Set story flag `{key}` to {value}")
            }
        }
        SpellEffect::PointWandNorth => "Point the wand north".to_owned(),
        SpellEffect::PriorIncantato => {
            "Reveal the recent spells cast by the currently used wand".to_owned()
        }
    }
}

fn spell_effect_contains_held_object_drop(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(spell_effect_contains_held_object_drop)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_contains_held_object_drop)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_contains_held_object_drop)
                })
        }
        SpellEffect::Area { effects, .. } => {
            effects.iter().any(spell_effect_contains_held_object_drop)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_contains_held_object_drop(effect)
        }
        _ => false,
    }
}

fn spell_effect_requires_held_object_target(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(spell_effect_requires_held_object_target)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_requires_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_requires_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => {
            effects.iter().any(spell_effect_requires_held_object_target)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_requires_held_object_target(effect)
        }
        _ => false,
    }
}

fn spell_effect_allows_optional_held_object_target(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => on_hit
            .iter()
            .any(spell_effect_allows_optional_held_object_target),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_allows_optional_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_allows_optional_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_allows_optional_held_object_target(effect)
        }
        _ => false,
    }
}

fn spell_effect_drop_distance(effect: &SpellEffect) -> Option<(u16, u16)> {
    match effect {
        SpellEffect::DropHeldObject {
            base_distance_feet,
            distance_feet_per_slot_above_base,
        } => Some((*base_distance_feet, *distance_feet_per_slot_above_base)),
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().find_map(spell_effect_drop_distance)
        }
        _ => None,
    }
}

fn knockback_spell_effect_preview(
    base_feet: u16,
    casting_modifier_multiplier: u8,
    feet_per_spell_level_above_base: u16,
) -> String {
    let base = format!(
        "Push the duel opponent {base_feet} ft + {casting_modifier_multiplier} ft × spellcasting modifier"
    );
    if feet_per_spell_level_above_base == 0 {
        base
    } else {
        format!("{base}; add {feet_per_spell_level_above_base} ft per spell level above base")
    }
}

fn area_spell_effect_preview(
    radius_feet: u16,
    push_non_center_on_failure_feet: Option<u16>,
    effects: &[SpellEffect],
) -> String {
    format!(
        "Choose a combatant as the center of a {radius_feet}-ft radius; each modeled creature in the area saves separately against one shared damage roll{}: {}",
        push_non_center_on_failure_feet.map_or_else(String::new, |feet| format!(
            "; a failed save pushes non-center creatures {feet} ft away"
        )),
        effects
            .iter()
            .map(spell_effect_preview)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn dispel_spell_effect_preview(
    automatic_spell_level: u8,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
    may_guarantee_success: bool,
) -> String {
    format!(
        "End one active spell of level {automatic_spell_level} or lower automatically; higher spells require a spellcasting check{}{}",
        if let Some(school) = required_school {
            format!(" (only {school})")
        } else if excludes_transfiguration {
            " (Transfiguration excluded)".to_owned()
        } else {
            String::new()
        },
        if may_guarantee_success {
            "; a configured character feature may guarantee success".to_owned()
        } else {
            String::new()
        }
    )
}

fn saving_throw_spell_effect_preview(
    ability: &ContentId,
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
    half_damage_on_success: bool,
) -> String {
    let ability = ability
        .as_str()
        .rsplit('.')
        .next()
        .unwrap_or(ability.as_str());
    let success = on_success
        .iter()
        .map(|effect| saving_throw_success_effect_preview(effect, half_damage_on_success))
        .collect::<Vec<_>>()
        .join(", ");
    let failure = on_failure
        .iter()
        .map(spell_effect_preview)
        .collect::<Vec<_>>()
        .join(", ");
    let success = if success.is_empty() {
        "no effect".to_owned()
    } else {
        success
    };
    let failure = if failure.is_empty() {
        "no effect".to_owned()
    } else {
        failure
    };
    format!(
        "Target makes a {ability} save against spell save DC; on failure: {failure}; on success: {success}"
    )
}

fn saving_throw_success_effect_preview(effect: &SpellEffect, half_damage: bool) -> String {
    if !half_damage {
        return spell_effect_preview(effect);
    }
    match effect {
        SpellEffect::Damage {
            dice, damage_type, ..
        } => format!("Half of {} {damage_type} damage", dice_expression(dice)),
        SpellEffect::CastingAbilityDamage { .. } => {
            let damage = spell_effect_preview(effect);
            format!(
                "Half of ({})",
                damage.strip_prefix("Deal ").unwrap_or(&damage)
            )
        }
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            damage_at_target_turn_end,
            target_duration_overrides,
        } => condition_spell_effect_preview(
            condition,
            *rounds,
            ends_on_save.as_ref(),
            *save_timing,
            damage_at_target_turn_end.as_ref(),
            target_duration_overrides,
            true,
        ),
        _ => spell_effect_preview(effect),
    }
}

fn damage_spell_effect_preview(
    dice: &[DiceGroup],
    damage_type: &ContentId,
    double_damage_to_magic_resistance: bool,
) -> String {
    let vulnerability = if double_damage_to_magic_resistance {
        "; double this damage against opponents with magical resistance"
    } else {
        ""
    };
    format!(
        "Deal {} {damage_type} damage{vulnerability}",
        dice_expression(dice)
    )
}

fn spell_effect_preview_with_catalog(
    effect: &SpellEffect,
    ruleset_catalog: &storyforge_core::RulesetCatalog,
) -> String {
    let preview = spell_effect_preview(effect);
    let SpellEffect::ApplyCondition { condition, .. } = effect else {
        return preview;
    };
    let Some(title) = ruleset_catalog
        .conditions
        .iter()
        .find(|definition| &definition.id == condition)
        .map(|definition| definition.title.as_str())
    else {
        return preview;
    };
    preview.replace(condition.as_str(), title)
}

fn condition_spell_effect_preview(
    condition: &ContentId,
    rounds: u16,
    ends_on_save: Option<&ContentId>,
    save_timing: storyforge_core::ConditionSaveTiming,
    damage_at_target_turn_end: Option<&storyforge_core::SpellDelayedDamage>,
    target_duration_overrides: &[storyforge_core::SpellConditionDurationOverride],
    half_delayed_damage: bool,
) -> String {
    use std::fmt::Write as _;

    let ending = ends_on_save.map_or_else(String::new, |ability| {
        let ability = ability.as_str().rsplit('.').next().unwrap_or(ability.as_str());
        let turn_phase = match save_timing {
            storyforge_core::ConditionSaveTiming::StartOfTurn => "start",
            storyforge_core::ConditionSaveTiming::EndOfTurn => "end",
            storyforge_core::ConditionSaveTiming::SpendAction => "by spending an action",
        };
        if save_timing == storyforge_core::ConditionSaveTiming::SpendAction {
            format!("; the target can end it with a {ability} save against spell save DC {turn_phase}")
        } else {
            format!(
                "; the target can end it with a {ability} save against spell save DC at the {turn_phase} of its turn"
            )
        }
    });
    let delayed_damage = damage_at_target_turn_end.map_or_else(String::new, |damage| {
        let damage_type = damage
            .damage_type
            .as_str()
            .rsplit('.')
            .next()
            .unwrap_or(damage.damage_type.as_str());
        let amount = dice_expression(&damage.dice);
        let amount = if half_delayed_damage {
            format!("half of {amount}")
        } else {
            amount
        };
        format!("; deal {amount} {damage_type} damage at the end of the target's next turn")
    });
    let mut target_durations = String::new();
    for duration in target_duration_overrides {
        let target = match duration.target_kind {
            storyforge_core::DuelCreatureKind::Living => "beings",
            storyforge_core::DuelCreatureKind::Humanoid => "humanoids",
            storyforge_core::DuelCreatureKind::Beast => "beasts",
            storyforge_core::DuelCreatureKind::Undead => "undead targets",
            storyforge_core::DuelCreatureKind::Construct => "constructs",
        };
        write!(
            target_durations,
            "; against {target}: {} rounds",
            duration.rounds
        )
        .expect("writing to a String cannot fail");
    }
    format!("Apply {condition} for {rounds} rounds{ending}{delayed_damage}{target_durations}")
}

fn casting_ability_healing_preview(
    dice: &[DiceGroup],
    ability_modifier_multiplier: u8,
    target_hp_at_most_percent: Option<u8>,
) -> String {
    let modifier_description = match ability_modifier_multiplier {
        1 => "casting ability modifier".to_owned(),
        2 => "twice the casting ability modifier".to_owned(),
        multiplier => format!("{multiplier} times the casting ability modifier"),
    };
    let healing = if dice.is_empty() {
        modifier_description
    } else if ability_modifier_multiplier == 1 {
        format!("{} + casting ability modifier", dice_expression(dice))
    } else {
        format!("{} + {modifier_description}", dice_expression(dice))
    };
    let threshold = target_hp_at_most_percent.map_or_else(String::new, |percent| {
        format!("; target must have at most {percent}% of max HP")
    });
    format!("Restore {healing} hit points{threshold}")
}

fn dice_expression(dice: &[DiceGroup]) -> String {
    dice.iter()
        .map(|group| format!("{}d{}", group.count, group.sides))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Returns whether the next creation step requires an actionable list focus.
fn creation_stage_uses_actions(stage: CreationStage) -> bool {
    matches!(
        stage,
        CreationStage::Background
            | CreationStage::Traits
            | CreationStage::CastingStyle
            | CreationStage::StudyInterest
            | CreationStage::MarketArrival
            | CreationStage::EquipmentShop
            | CreationStage::CompanionShop
            | CreationStage::WandShop
            | CreationStage::AbilityScores
    )
}

/// Maps detail-panel focus values to the compact tab index.
///
/// Story and Inventory are not part of the compact tab strip, so they return
/// `None`.
fn detail_panel_index(focus: Focus) -> Option<usize> {
    match focus {
        Focus::Actions => Some(0),
        Focus::Character => Some(1),
        Focus::Quest => Some(2),
        Focus::Log => Some(3),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use storyforge_content::{
        BuybackDefinition, ShopCatalog, ShopDefinition, ShopProductDefinition,
    };
    use storyforge_core::{
        CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition, CharacterResource,
        CharacterSpellcasting, ClassLevel, CombatState, CombatTarget, ContentId,
        CreationCategoryDefinition, CreationStage, DiceGroup, DiceRollRequest, DuelSetup,
        Equipment, EquipmentSlot, GameCommand, GameEngine, GameEvent, GameState, Inventory,
        InventoryItemRules, InventoryRules, ItemDefinition, ItemKind, ItemQuality,
        LevelUpChoiceGrant, LevelUpSelection, MagicEvent, Money, PriceModifiers, RollMode, Shop,
        SpellEffect, SpellPreparation, SpellUpcastStep, WorldState, apply_option, derive_character,
    };

    use super::{
        App, CharacterCreationState, Focus, LEGACY_SAVE_SCHEMA_VERSION,
        LEGACY_VERSIONED_SAVE_SCHEMA_VERSION, LevelUpMode, PREVIOUS_SAVE_SCHEMA_VERSION,
        SAVE_SCHEMA_VERSION, SCHEMA_EIGHT_SAVE_SCHEMA_VERSION, SCHEMA_FIVE_SAVE_SCHEMA_VERSION,
        SCHEMA_FOUR_SAVE_SCHEMA_VERSION, SCHEMA_NINE_SAVE_SCHEMA_VERSION,
        SCHEMA_SEVEN_SAVE_SCHEMA_VERSION, SCHEMA_SIX_SAVE_SCHEMA_VERSION,
        SCHEMA_THREE_SAVE_SCHEMA_VERSION, SaveCompatibility, SaveEnvelope, SavePayload, SaveSlot,
        Screen, archive_save, backup_path, campaign_engine, decode_save, initial_game_state,
        load_campaign, preserve_incompatible_save, read_save, recoverable_write, temp_path,
    };
    use crate::theme::{Theme, ThemeId};

    #[test]
    fn q_should_request_quit() {
        let mut app = App {
            screen: Screen::Story,
            ..App::default()
        };

        let key = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);

        app.handle_event(&Event::Key(key));

        assert!(app.should_quit);
    }

    #[test]
    fn pending_reaction_spellbook_only_lists_available_reactions() {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let campaign = load_campaign(&pack).expect("demo campaign should load");
        let protego = ContentId::new("ww.spell.protego").expect("valid spell ID");
        let mut state =
            GameState::new(ContentId::new("academy.scene.arrival").expect("valid scene ID"));
        state.character = Some(CharacterAggregate::new(
            campaign.ruleset.manifest.id.clone(),
            "test-fingerprint".to_owned(),
        ));
        let mut combat = CombatState::from_setup(DuelSetup {
            encounter_id: ContentId::new("test.encounter.reaction").expect("valid encounter ID"),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 20,
            enemy_ac: 12,
            enemy_attack_bonus: 2,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_held_objects: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            opponent: None,
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            item_heal: 4,
        });
        combat.pending_enemy_attack = Some(storyforge_core::PendingEnemyAttack {
            roll: storyforge_core::DiceRoll {
                request: DiceRollRequest {
                    label: "shade attack".to_owned(),
                    dice: vec![DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 2,
                    mode: RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![storyforge_core::RolledDie {
                    sides: 20,
                    value: 12,
                    kept: true,
                }],
                total: 14,
            },
            target_ac: 12,
            available_spells: vec![protego.clone()],
        });
        state.combat = Some(combat);
        let engine = campaign_engine(state, &campaign).expect("campaign engine should build");
        let mut app = App {
            engine,
            campaign: Some(campaign),
            screen: Screen::Story,
            ..App::default()
        };

        app.update(crate::action::UiAction::OpenSpellbook);

        let entries = app.spellbook_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, protego);
        assert_eq!(app.screen, Screen::Spellbook);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks the ordered W&W patch compatibility chain"
    )]
    #[test]
    fn standalone_wands_wizards_spell_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.129",
            "1.4-storyforge.130",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.129",
            "1.4-storyforge.130",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.131",
            "1.4-storyforge.132",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.131",
            "1.4-storyforge.132",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.103",
            "1.4-storyforge.104",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.104",
            "1.4-storyforge.105",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.103",
            "1.4-storyforge.105",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.102",
            "1.4-storyforge.104",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.29",
            "1.4-storyforge.30",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.30",
            "1.4-storyforge.31",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.31",
            "1.4-storyforge.32",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.32",
            "1.4-storyforge.33",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.33",
            "1.4-storyforge.34",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.35",
            "1.4-storyforge.36",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.36",
            "1.4-storyforge.37",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.37",
            "1.4-storyforge.38",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.38",
            "1.4-storyforge.39",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.39",
            "1.4-storyforge.40",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.40",
            "1.4-storyforge.41",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.42",
            "1.4-storyforge.43",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.43",
            "1.4-storyforge.44",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.44",
            "1.4-storyforge.45",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.45",
            "1.4-storyforge.46",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.46",
            "1.4-storyforge.47",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.47",
            "1.4-storyforge.48",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.48",
            "1.4-storyforge.49",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.49",
            "1.4-storyforge.50",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.50",
            "1.4-storyforge.51",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.51",
            "1.4-storyforge.52",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.52",
            "1.4-storyforge.53",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.53",
            "1.4-storyforge.54",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.54",
            "1.4-storyforge.55",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.55",
            "1.4-storyforge.56",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.56",
            "1.4-storyforge.57",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.57",
            "1.4-storyforge.58",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.58",
            "1.4-storyforge.59",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.59",
            "1.4-storyforge.60",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.60",
            "1.4-storyforge.61",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.61",
            "1.4-storyforge.62",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.63",
            "1.4-storyforge.64",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.64",
            "1.4-storyforge.65",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.65",
            "1.4-storyforge.66",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.66",
            "1.4-storyforge.67",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.30",
            "1.4-storyforge.32",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.29",
            "1.4-storyforge.31",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.25",
            "1.4-storyforge.26",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "some-other-ruleset",
            "1.4-storyforge.25",
            "1.4-storyforge.26",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.81",
            "1.4-storyforge.82",
        ));
    }

    #[test]
    fn down_on_story_should_dispatch_to_the_engine() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");
        let arrival = ContentId::new("academy.scene.arrival").expect("valid arrival ID");
        app.engine = GameEngine::new(GameState::new(arrival), 42);
        app.screen = Screen::Story;
        app.select_focus(Focus::Actions);
        app.update(crate::action::UiAction::MoveDown);

        assert_eq!(app.engine.state().selected_choice, 1);
    }

    #[test]
    fn loaded_market_inventory_limits_creation_shop_options() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");
        app.creation.stage = storyforge_core::CreationStage::WandShop;
        app.creation.wand_candidates.clear();

        let options = app.creation_options();

        assert_eq!(options.len(), 4);
        assert!(
            options
                .iter()
                .all(|option| option.id.as_str().starts_with("ww.wand."))
        );
    }

    #[test]
    fn selected_veela_skill_remains_available_when_revisiting_its_creation_step() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");
        app.creation.stage = CreationStage::Configured;
        app.creation.configured_step = app
            .campaign
            .as_ref()
            .expect("demo campaign should be loaded")
            .ruleset
            .catalog
            .creation_steps
            .iter()
            .position(|step| step.id.as_str() == "ww.step.veela-charm-skill")
            .expect("Veela skill step should exist");
        app.creation.draft.selections.insert(
            ContentId::new("ww.category.feat").expect("valid category ID"),
            vec![ContentId::new("ww.feat.veela-charm").expect("valid feat ID")],
        );
        let skill_id =
            ContentId::new("ww.veela-charm-skill.intimidation").expect("valid skill choice ID");
        app.creation.draft.selections.insert(
            ContentId::new("ww.category.veela-charm-skill").expect("valid category ID"),
            vec![skill_id.clone()],
        );
        app.creation.draft.selections.insert(
            ContentId::new("ww.category.skills").expect("valid category ID"),
            vec![ContentId::new("ww.training.deception").expect("valid skill choice ID")],
        );

        let options = app.creation_options();

        assert!(options.iter().any(|option| option.id == skill_id));
        assert!(
            !options
                .iter()
                .any(|option| { option.id.as_str() == "ww.veela-charm-skill.deception" })
        );
    }

    #[test]
    fn creation_log_waits_until_name_confirmation() {
        let mut app = App::default();

        app.handle_event(&Event::Key(KeyEvent::new(
            KeyCode::Char('A'),
            KeyModifiers::NONE,
        )));
        assert_eq!(app.creation_log.as_slice(), &[] as &[String]);

        app.handle_event(&Event::Key(KeyEvent::new(
            KeyCode::Enter,
            KeyModifiers::NONE,
        )));
        assert_eq!(
            app.creation_log.first(),
            Some(&"A name settles onto the page.".to_owned())
        );
    }

    #[test]
    fn creation_choices_use_separate_catalog_stages() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");

        app.creation.stage = storyforge_core::CreationStage::Background;
        assert!(
            app.creation_options()
                .iter()
                .all(|option| option.id.as_str().starts_with("ww.background."))
        );

        app.creation.stage = storyforge_core::CreationStage::Traits;
        assert!(
            app.creation_options()
                .iter()
                .all(|option| option.id.as_str().starts_with("ww.feat."))
        );
    }

    #[test]
    fn selecting_a_ruleset_house_updates_the_palette() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");
        app.creation.stage = storyforge_core::CreationStage::MarketArrival;
        app.creation_selected = 0;

        app.confirm_creation();

        assert_eq!(
            app.creation
                .draft
                .affiliation
                .as_ref()
                .map(ToString::to_string),
            Some("ww.house.gryffindor".to_owned())
        );
        assert_eq!(app.theme_id, ThemeId::Lion);
    }

    #[test]
    fn creation_confirmation_moves_focus_to_actions() {
        let mut app = App::default();
        app.creation.draft.name = "Aster".to_owned();
        app.creation.draft.pronouns = "they/them".to_owned();
        app.update(crate::action::UiAction::Confirm);

        assert_eq!(
            app.creation.stage,
            storyforge_core::CreationStage::Background
        );
        assert_eq!(app.focus, Focus::Actions);
    }

    #[test]
    fn campaign_menu_discovers_and_loads_the_demo_campaign() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let campaigns = manifest_dir.join("../../campaigns");
        let mut app = App::campaign_menu(&campaigns).expect("campaign menu should load");

        assert_eq!(app.screen, Screen::StartMenu);
        assert_eq!(app.campaign_choices.len(), 1);
        assert_eq!(app.campaign_choices[0].title, "The Ashen Academy");
        assert!(app.campaign_choices[0].error.is_none());

        app.update(crate::action::UiAction::Confirm);
        app.update(crate::action::UiAction::Confirm);

        assert_eq!(app.screen, Screen::Creation);
        assert_eq!(
            app.campaign
                .as_ref()
                .map(|campaign| campaign.manifest.id.as_str()),
            Some("academy-demo")
        );
    }

    #[test]
    fn new_game_state_should_install_campaign_shop_stock() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&pack).expect("demo campaign should load");
        let shop_id = ContentId::new("academy.shop.fixture").expect("valid shop ID");
        let item_id = ContentId::new("academy.item.fixture").expect("valid item ID");
        campaign.shops = ShopCatalog {
            shops: vec![ShopDefinition {
                id: shop_id.clone(),
                title: "Fixture Shop".to_owned(),
                location: ContentId::new("academy.location.lantern-row")
                    .expect("valid location ID"),
                products: vec![ShopProductDefinition {
                    item: item_id.clone(),
                    stock: 3,
                    base_unit_price: Money::new(5).expect("valid price"),
                    modifiers: PriceModifiers::default(),
                    buyback: None,
                }],
            }],
        };

        let state = initial_game_state(&campaign).expect("new game state should build");
        let shop = state
            .shops
            .get(&shop_id)
            .expect("shop stock should be loaded");
        assert_eq!(shop.stock(&item_id), Some(3));
        let quote = shop
            .quote_buy(&item_id, 2)
            .expect("stock should be quotable");
        assert_eq!(quote.total(), Money::new(10).expect("valid quote total"));
    }

    fn spellbook_fixture(
        preparation: SpellPreparation,
        can_rest: bool,
        effect: SpellEffect,
    ) -> (App, ContentId, PathBuf) {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_new_pack(&pack).expect("demo campaign should load");
        let save_dir = temporary_save_dir();
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        campaign.root = save_dir.clone();
        let class_id = ContentId::new("ww.casting.willpower").expect("valid class ID");
        campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id == class_id)
            .expect("Willpower should have a magic profile")
            .preparation = preparation;
        let spell_id = campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.level > 0)
            .expect("the campaign should define a leveled spell")
            .id
            .clone();
        let spell_definition = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("selected spell should exist");
        if matches!(&effect, SpellEffect::PriorIncantato) {
            spell_definition.level = 0;
            spell_definition.casting.targets = storyforge_core::SpellTargets::SelfOnly;
        }
        spell_definition.effects = vec![effect];
        let mut character = CharacterAggregate::new(
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
        );
        character.classes.push(ClassLevel {
            class_id,
            level: 1,
            hit_die: 10,
        });
        character.spellcasting.known_spells.push(spell_id.clone());
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.resources.insert(
            ContentId::new("test.resource.focus").expect("valid resource ID"),
            CharacterResource {
                current: 0,
                maximum: 2,
            },
        );

        let mut state = GameState::new(campaign.manifest.entry_scene.clone());
        state.character = Some(character);
        state.world = Some(WorldState::new(
            ContentId::new("academy.location.lantern-row").expect("valid location ID"),
            can_rest,
            Vec::new(),
        ));
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should load");
        app.campaign = Some(campaign);
        app.screen = Screen::Story;
        (app, spell_id, save_dir)
    }

    fn spellbook_expelliarmus_fixture() -> (App, ContentId, Vec<ContentId>, PathBuf) {
        let effect = SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::DropHeldObject {
                base_distance_feet: 10,
                distance_feet_per_slot_above_base: 10,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        };
        let (mut app, spell_id, save_dir) =
            spellbook_fixture(SpellPreparation::KnownSpells, true, effect);
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("fixture spell should exist");
        spell.title = "Expelliarmus".to_owned();
        spell.level = 2;
        spell.casting.targets = storyforge_core::SpellTargets::OpponentWithin { feet: 60 };

        let held_objects = vec![
            storyforge_core::HeldDuelObject {
                id: ContentId::new("test.object.opponent-wand").unwrap(),
                title: "Opponent's wand".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
            storyforge_core::HeldDuelObject {
                id: ContentId::new("test.object.opponent-book").unwrap(),
                title: "Spellbook".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
        ];
        let object_ids = held_objects
            .iter()
            .map(|object| object.id.clone())
            .collect();
        let mut state = app.engine.state().clone();
        let character = state
            .character
            .as_mut()
            .expect("spellbook fixture should have a character");
        for level in [2, 3] {
            character.spellcasting.slots.insert(
                level,
                storyforge_core::CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        state.combat = Some(storyforge_core::CombatState::from_setup(
            storyforge_core::DuelSetup {
                encounter_id: ContentId::new("test.encounter.expelliarmus-ui").unwrap(),
                enemy_name: "Training Dummy".to_owned(),
                enemy_hp: 20,
                enemy_ac: 12,
                enemy_attack_bonus: -20,
                enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
                enemy_damage_resistances: Vec::new(),
                enemy_damage_immunities: Vec::new(),
                enemy_damage_vulnerabilities: Vec::new(),
                enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
                enemy_damage: storyforge_core::DiceRollRequest {
                    label: "Training Dummy damage".to_owned(),
                    dice: vec![storyforge_core::DiceGroup { count: 1, sides: 4 }],
                    modifier: 0,
                    mode: storyforge_core::RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                enemy_basic_attack_damage_type: None,
                opponent: Some(storyforge_core::DuelOpponent {
                    kind: storyforge_core::DuelCreatureKind::Living,
                    distance_feet: 30,
                    visible: true,
                    hostile: true,
                    attracted_to_character: false,
                    magical_resistance: false,
                    size: Some(storyforge_core::CreatureSize::Medium),
                    on_ground: Some(true),
                    wearing_shoes: None,
                }),
                enemy_held_objects: held_objects,
                movement: None,
                enemy_spell_action: None,
                escape_dc: 13,
                victory_target: None,
                escape_target: None,
                defeat_target: None,
                item_name: "Ember tonic".to_owned(),
                item_heal: 0,
            },
        ));
        app.engine = campaign_engine(state, &campaign).expect("fixture campaign should build");
        app.campaign = Some(campaign);
        app.screen = Screen::Story;
        (app, spell_id, object_ids, save_dir)
    }

    fn level_up_fixture(level: u8) -> (App, PathBuf) {
        level_up_fixture_for_class(level, "ww.casting.willpower", None)
    }

    fn level_up_fixture_for_class(
        level: u8,
        class_identifier: &str,
        school_identifier: Option<&str>,
    ) -> (App, PathBuf) {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_new_pack(&pack).expect("demo campaign should load");
        let save_dir = temporary_save_dir();
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        campaign.root = save_dir.clone();
        let class_id = ContentId::new(class_identifier).expect("valid class ID");
        let profile = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class_id)
            .expect("Willpower should have a magic profile");
        let progression = profile
            .progression_at(level)
            .expect("the requested class level should be configured");
        let grants = profile
            .spell_grants
            .iter()
            .filter(|grant| grant.source == class_id)
            .flat_map(|grant| grant.spells.iter().cloned())
            .collect::<Vec<_>>();
        let cantrip_count = usize::from(progression.cantrips_known);
        let spell_count = usize::from(progression.spells_known);
        let cantrips = campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .filter(|spell| spell.level == 0 && grants.contains(&spell.id))
            .map(|spell| spell.id.clone())
            .take(cantrip_count)
            .collect::<Vec<_>>();
        let spells = campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .filter(|spell| spell.level > 0 && grants.contains(&spell.id))
            .map(|spell| spell.id.clone())
            .take(spell_count)
            .collect::<Vec<_>>();
        assert_eq!(cantrips.len(), cantrip_count);
        assert_eq!(spells.len(), spell_count);

        let mut character = CharacterAggregate::new(
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
        );
        let hit_die = campaign
            .ruleset
            .catalog
            .classes
            .iter()
            .find(|class| class.id == class_id)
            .expect("the casting style should have a class definition")
            .hit_die;
        character.classes.push(ClassLevel {
            class_id: class_id.clone(),
            level,
            hit_die,
        });
        character.experience = level
            .checked_add(1)
            .and_then(|next| {
                campaign
                    .ruleset
                    .catalog
                    .experience
                    .threshold_for_level(next)
            })
            .unwrap_or_default();
        character
            .spellcasting
            .known_spells
            .extend(cantrips.into_iter().chain(spells));
        character.selections.insert(
            ContentId::new("ww.category.casting_style").expect("valid category ID"),
            vec![class_id],
        );
        if let Some(school_identifier) = school_identifier {
            character.selections.insert(
                ContentId::new("ww.category.school").expect("valid category ID"),
                vec![ContentId::new(school_identifier).expect("valid school ID")],
            );
        }
        let mut state = initial_game_state(&campaign).expect("game state should load");
        state.character = Some(character);
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should load");
        app.campaign = Some(campaign);
        app.screen = Screen::Story;
        (app, save_dir)
    }

    fn assert_spell_deflection_redirected_and_spent(app: &App) {
        assert!(app.engine.state().event_log.iter().any(|event| matches!(
            event,
            GameEvent::CombatHostileSpellDeflected(deflection)
                if deflection.redirect_target == Some(CombatTarget::Enemy)
        )));
        assert!(app
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_none() && combat.enemy_hp < 100));
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().resources
                [&ContentId::new("ww.resource.sorcery_points").unwrap()]
                .current,
            0
        );
    }

    fn assert_hostile_spell_prompt_at_80x24(app: &App, expected_lines: &[&str]) {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| crate::ui::render(frame, app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let rendered = (0..buffer.area.height)
            .map(|row| {
                (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");

        for expected in expected_lines {
            assert!(
                rendered.contains(expected),
                "missing {expected:?}: {rendered}"
            );
        }
    }

    fn assert_hostile_spell_decline_scrolls_into_view(app: &mut App) {
        let choice_count = app.combat_action_choice_count();
        app.engine
            .dispatch(GameCommand::SelectNextChoice { choice_count });
        assert_eq!(app.engine.state().selected_choice, 2);
        assert_hostile_spell_prompt_at_80x24(app, &["Cast Langlock at level 3"]);
        app.engine
            .dispatch(GameCommand::SelectNextChoice { choice_count });
        assert_eq!(app.engine.state().selected_choice, 3);
        assert_hostile_spell_prompt_at_80x24(app, &["Allow the spell to resolve"]);
        app.engine
            .dispatch(GameCommand::SelectPreviousChoice { choice_count });
        assert_eq!(app.engine.state().selected_choice, 2);
    }

    fn select_spell_deflection_redirect(app: &mut App) {
        app.engine.dispatch(GameCommand::SelectPreviousChoice {
            choice_count: app.combat_action_choice_count(),
        });
        assert_eq!(app.engine.state().selected_choice, 1);
    }

    fn assert_hostile_spell_reaction_choices_at_80x24(app: &App) {
        assert_hostile_spell_prompt_at_80x24(
            app,
            &[
                "REACTION:",
                "Spell Deflection costs 2 Sorcery Points.",
                "Deflect without redirection",
                "Redirect to Test Opponent",
            ],
        );
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the integration test verifies hostile spell redirection through save and resume"
    )]
    #[test]
    fn story_actions_can_redirect_a_pending_hostile_spell_and_persist_the_reaction() {
        let (mut app, save_dir) = level_up_fixture(3);
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        let mut state = app.engine.state().clone();
        let spell_id = campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.level == 1)
            .expect("the ruleset should define a first-level spell")
            .id
            .clone();
        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("the selected spell should exist");
        spell.effects = vec![SpellEffect::Damage {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
            damage_type: ContentId::new("core.damage.force").unwrap(),
            double_damage_to_magic_resistance: false,
        }];
        let character = state.character.as_mut().unwrap();
        character.spellcasting.casting_ability =
            Some(ContentId::new("core.ability.intelligence").unwrap());
        character
            .features
            .insert(ContentId::new("ww.feature.willpower.spell-deflection").unwrap());
        character.spellcasting.known_spells.push(spell_id.clone());
        let langlock = ContentId::new("ww.spell.langlock").unwrap();
        character.spellcasting.known_spells.push(langlock.clone());
        character
            .spellcasting
            .prepared_spells
            .push(langlock.clone());
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.resources.insert(
            ContentId::new("ww.resource.sorcery_points").unwrap(),
            CharacterResource {
                current: 2,
                maximum: 2,
            },
        );
        let action = storyforge_core::DuelHostileSpellAction {
            spell: spell_id,
            cast_level: 1,
            caster_level: 3,
            save_dc: 14,
            spell_attack_bonus: None,
            spellcasting_ability_modifier: None,
            directly_targeted: vec![CombatTarget::Player],
            area_targets: Vec::new(),
        };
        let setup = storyforge_core::DuelSetup {
            encounter_id: ContentId::new("test.encounter.spell-deflection").unwrap(),
            enemy_name: "Test Opponent".to_owned(),
            enemy_hp: 100,
            enemy_ac: 12,
            enemy_attack_bonus: -20,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_held_objects: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            enemy_damage: storyforge_core::DiceRollRequest {
                label: "opponent damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: storyforge_core::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            opponent: Some(storyforge_core::DuelOpponent {
                visible: true,

                hostile: true,

                attracted_to_character: false,
                kind: storyforge_core::DuelCreatureKind::Living,
                distance_feet: 10,
                magical_resistance: false,
                size: None,
                on_ground: None,
                wearing_shoes: None,
            }),
            movement: None,
            enemy_spell_action: Some(Box::new(action.clone())),
            escape_dc: 30,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            item_heal: 4,
        };
        let mut combat = storyforge_core::CombatState::from_setup(setup);
        combat.pending_enemy_spell = Some(Box::new(storyforge_core::PendingEnemySpell {
            action,
            casting_save: None,
        }));
        state.combat = Some(combat);
        state.selected_choice = 1;
        let langlock_reaction_state = state.clone();
        campaign.root = save_dir.clone();
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should load");
        app.campaign = Some(campaign);
        app.screen = Screen::Story;
        app.focus = Focus::Actions;
        assert!(
            app.pending_hostile_spell_options().is_some(),
            "the level-three Willpower character should have deflection choices"
        );
        assert!(
            app.pending_hostile_spell_interruption_options().is_some(),
            "Langlock eligibility failed; known spells: {:?}, spell: {:?}, profile: {:?}",
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .known_spells,
            app.campaign
                .as_ref()
                .unwrap()
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.langlock"),
            app.engine.state().character.as_ref().unwrap().classes
        );
        assert_hostile_spell_reaction_choices_at_80x24(&app);
        assert_hostile_spell_decline_scrolls_into_view(&mut app);

        select_spell_deflection_redirect(&mut app);
        app.confirm_story_choice();
        assert_spell_deflection_redirected_and_spent(&app);

        app.engine = campaign_engine(
            langlock_reaction_state,
            app.campaign
                .as_ref()
                .expect("campaign should remain loaded"),
        )
        .expect("Langlock reaction engine should build");
        app.engine
            .dispatch(GameCommand::SelectNextChoice { choice_count: 4 });
        assert_eq!(app.engine.state().selected_choice, 2);
        app.confirm_hostile_spell_reaction();
        assert!(
            app.engine.state().event_log.iter().any(|event| matches!(
                event,
                GameEvent::TargetedSpellCast(cast)
                    if cast.magic_events.iter().any(|event| matches!(
                        event,
                        MagicEvent::SpellCastResolved { resolution }
                            if resolution.spell == langlock
                    ))
            )),
            "Langlock did not dispatch: {:?}",
            app.creation_message
        );
        assert!(
            !app.engine
                .state()
                .event_log
                .iter()
                .any(|event| matches!(event, GameEvent::CombatHostileSpellCast(_)))
        );
        assert!(app.engine.state().combat.as_ref().is_some_and(|combat| {
            combat.pending_enemy_spell.is_none()
                && combat.enemy_hp == 100
                && combat.conditions.iter().any(|condition| {
                    condition.condition == ContentId::new("ww.condition.langlock").unwrap()
                        && condition.rounds_remaining == 1
                })
        }));
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&3]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn intellect_level_three_auto_stages_both_school_features_and_required_followup() {
        let (mut app, save_dir) =
            level_up_fixture_for_class(2, "ww.casting.intellect", Some("ww.school.jinxes"));
        let school_features =
            ContentId::new("ww.category.intellect_school_features_level_3").unwrap();
        let auror_skills = ContentId::new("ww.category.auror-training-skills").unwrap();

        app.open_level_up();

        let workflow = app
            .level_up
            .as_ref()
            .expect("Intellect level-up should open");
        assert_eq!(workflow.next_level, 3);
        assert_eq!(
            workflow.selection.new_feature_choices[&school_features],
            vec![
                ContentId::new("ww.school_feature.jinxes.intellect-level-3.auror-training")
                    .unwrap(),
                ContentId::new("ww.school_feature.jinxes.intellect-level-3.curse-breaking")
                    .unwrap(),
            ]
        );
        assert_eq!(workflow.feature_choices.len(), 2);
        assert_eq!(workflow.feature_choices[1].category, auror_skills);
        assert_eq!(workflow.feature_choices[1].minimum, 2);

        app.level_up.as_mut().unwrap().mode = LevelUpMode::FeatureChoices(1);
        assert_eq!(app.level_up_feature_choice_candidates().len(), 4);

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn willpower_signature_spell_candidates_are_only_known_third_level_spells() {
        let (mut app, save_dir) = level_up_fixture(19);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let (metamagic_category, metamagic_choices) = {
            let profile = campaign
                .ruleset
                .catalog
                .magic_profiles
                .iter()
                .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
                .unwrap();
            let category_id = profile.metamagic_category.clone().unwrap();
            let count = usize::from(profile.progression_at(19).unwrap().metamagic_options);
            let category = campaign
                .ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id == category_id)
                .unwrap();
            (category_id, category.options[..count].to_vec())
        };
        let character = state.character.as_mut().unwrap();
        character.spellcasting.known_spells.truncate(26);
        character.spellcasting.known_spells.extend([
            ContentId::new("ww.spell.deprimo").unwrap(),
            ContentId::new("ww.spell.depulso").unwrap(),
            ContentId::new("ww.spell.langlock").unwrap(),
        ]);
        character
            .selections
            .insert(metamagic_category, metamagic_choices);
        app.engine = campaign_engine(state, campaign).expect("campaign rules should load");

        app.open_level_up();
        assert!(
            app.level_up_modes()
                .contains(&LevelUpMode::FeatureChoices(0))
        );
        app.level_up.as_mut().unwrap().mode = LevelUpMode::FeatureChoices(0);
        let candidates = app
            .level_up_feature_choice_candidates()
            .iter()
            .map(|option| option.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            candidates,
            vec!["ww.spell.deprimo", "ww.spell.depulso", "ww.spell.langlock"]
        );

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn level_up_review_rejects_incomplete_required_spell_picks() {
        let (mut app, save_dir) = level_up_fixture(1);
        app.update(crate::action::UiAction::OpenLevelUp);
        app.update(crate::action::UiAction::CycleSelectionMode);
        app.update(crate::action::UiAction::CycleSelectionMode);
        app.update(crate::action::UiAction::Confirm);

        assert_eq!(
            app.engine.state().character.as_ref().unwrap().classes[0].level,
            1
        );
        assert!(
            app.level_up
                .as_ref()
                .and_then(|workflow| workflow.message.as_deref())
                .is_some_and(|message| message.contains("Complete the required picks"))
        );

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn level_up_screen_stages_spell_exchange_and_applies_only_on_review() {
        let (mut app, save_dir) = level_up_fixture(1);
        let known_before = app
            .engine
            .state()
            .character
            .as_ref()
            .expect("character should be installed")
            .spellcasting
            .known_spells
            .clone();

        app.update(crate::action::UiAction::OpenLevelUp);
        assert_eq!(app.screen, Screen::LevelUp);
        assert_eq!(
            app.level_up_modes(),
            vec![
                LevelUpMode::Spells,
                LevelUpMode::Replacements,
                LevelUpMode::Review
            ]
        );
        assert!(
            app.level_up_candidates()
                .iter()
                .all(|spell| spell.level == 1)
        );

        app.update(crate::action::UiAction::Confirm);
        let new_spell = app
            .level_up
            .as_ref()
            .and_then(|workflow| workflow.selection.new_spells.first())
            .expect("level two should grant one spell")
            .clone();
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().classes[0].level,
            1,
            "staging a spell must not mutate the character"
        );

        app.update(crate::action::UiAction::CycleSelectionMode);
        let eligible = app.level_up_candidates();
        let index = eligible.iter().position(|spell| spell.level > 0).unwrap();
        let replaced_spell = eligible[index].id.clone();
        app.level_up.as_mut().unwrap().selected = index;
        assert!(known_before.contains(&replaced_spell));
        app.update(crate::action::UiAction::Confirm);
        assert_eq!(
            app.level_up
                .as_ref()
                .and_then(|workflow| workflow.pending_replacement_source.as_ref()),
            Some(&replaced_spell)
        );
        let replacement_spell = app.level_up_candidates()[0].id.clone();
        assert!(!known_before.contains(&replacement_spell));
        app.update(crate::action::UiAction::Confirm);
        app.update(crate::action::UiAction::CycleSelectionMode);
        assert_eq!(
            app.level_up.as_ref().map(|workflow| workflow.mode),
            Some(LevelUpMode::Review)
        );
        app.update(crate::action::UiAction::Confirm);

        let character = app
            .engine
            .state()
            .character
            .as_ref()
            .expect("character should remain installed");
        assert_eq!(character.classes[0].level, 2);
        assert!(
            !character
                .spellcasting
                .known_spells
                .contains(&replaced_spell)
        );
        assert!(
            character
                .spellcasting
                .known_spells
                .contains(&replacement_spell)
        );
        assert!(character.spellcasting.known_spells.contains(&new_spell));
        assert_eq!(character.spellcasting.known_spells.len(), 8);
        assert!(
            app.engine
                .state()
                .event_log
                .iter()
                .any(|event| matches!(event, GameEvent::CharacterLeveledUp { .. }))
        );
        assert!(save_dir.join(".storyforge-save.ron").exists());
        assert_eq!(app.screen, Screen::Story);

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn level_up_cantrip_exchange_stays_staged_until_review_and_resumes() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture(1);
        let before = app
            .engine
            .state()
            .character
            .as_ref()
            .unwrap()
            .spellcasting
            .known_spells
            .clone();
        app.update(UiAction::OpenLevelUp);
        app.update(UiAction::Confirm);
        app.update(UiAction::CycleSelectionMode);
        let eligible = app.level_up_candidates();
        let source = eligible.iter().position(|spell| spell.level == 0).unwrap();
        let previous = eligible[source].id.clone();
        app.level_up.as_mut().unwrap().selected = source;
        app.update(UiAction::Confirm);
        let destinations = app.level_up_candidates();
        assert!(!destinations.is_empty());
        assert!(
            destinations
                .iter()
                .all(|spell| spell.level == 0 && !before.contains(&spell.id))
        );
        let replacement = destinations[0].id.clone();
        app.update(UiAction::Confirm);
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .known_spells,
            before
        );
        app.update(UiAction::CycleSelectionMode);
        assert_eq!(app.level_up.as_ref().unwrap().mode, LevelUpMode::Review);
        app.update(UiAction::Confirm);
        assert_eq!(app.screen, Screen::Story);

        let campaign = app.campaign.as_ref().unwrap();
        let (resume, migrated) = read_save(
            &super::save_path(campaign),
            campaign.manifest.id.as_str(),
            &campaign.fingerprint,
            campaign.ruleset.manifest.id.as_str(),
            &campaign.ruleset.manifest.version,
            &campaign.ruleset.fingerprint,
        )
        .unwrap();
        assert!(!migrated);
        let resumed = resume.payload.game.character.as_ref().unwrap();
        assert!(!resumed.spellcasting.known_spells.contains(&previous));
        assert!(resumed.spellcasting.known_spells.contains(&replacement));
        assert_eq!(resumed.classes[0].level, 2);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn level_up_can_roll_hit_points_on_confirmation_and_resume() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture(1);
        let before = app.engine.state().rng_counter;
        app.update(UiAction::OpenLevelUp);
        app.update(UiAction::Confirm);
        app.update(UiAction::CycleSelectionMode);
        app.update(UiAction::CycleSelectionMode);
        assert_eq!(app.level_up.as_ref().unwrap().mode, LevelUpMode::Review);
        app.update(UiAction::MoveRight);
        assert!(app.level_up.as_ref().unwrap().selection.roll_hit_points);
        assert_eq!(app.engine.state().rng_counter, before);
        assert!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .hit_point_rolls
                .is_empty()
        );
        app.update(UiAction::Confirm);
        assert_eq!(app.screen, Screen::Story);
        assert_eq!(app.engine.state().rng_counter, before + 1);

        let campaign = app.campaign.as_ref().unwrap();
        let (resume, migrated) = read_save(
            &super::save_path(campaign),
            campaign.manifest.id.as_str(),
            &campaign.fingerprint,
            campaign.ruleset.manifest.id.as_str(),
            &campaign.ruleset.manifest.version,
            &campaign.ruleset.fingerprint,
        )
        .expect("the rolled level-up should resume from disk");
        assert!(!migrated);
        assert_eq!(resume.payload.game, *app.engine.state());
        let resumed = campaign_engine(resume.payload.game, campaign).unwrap();
        let character = resumed.state().character.as_ref().unwrap();
        let class = &character.classes[0];
        let roll = character.hit_point_rolls[&class.class_id][&2];
        assert!((1..=10).contains(&roll));
        let hp = ContentId::new("core.resource.hit_points").unwrap();
        assert_eq!(character.resources[&hp].maximum, 10 + i32::from(roll));
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn level_up_screen_stages_and_applies_metamagic_options() {
        let (mut app, save_dir) = level_up_fixture(2);

        app.update(crate::action::UiAction::OpenLevelUp);

        assert_eq!(app.screen, Screen::LevelUp);
        assert_eq!(
            app.level_up_modes(),
            vec![
                LevelUpMode::Spells,
                LevelUpMode::Replacements,
                LevelUpMode::Metamagic,
                LevelUpMode::Review
            ]
        );
        let new_spell = app.level_up_candidates()[0].id.clone();
        app.update(crate::action::UiAction::Confirm);
        assert_eq!(
            app.level_up.as_ref().unwrap().selection.new_spells,
            vec![new_spell]
        );

        app.update(crate::action::UiAction::CycleSelectionMode);
        app.update(crate::action::UiAction::CycleSelectionMode);
        assert_eq!(
            app.level_up.as_ref().map(|workflow| workflow.mode),
            Some(LevelUpMode::Metamagic)
        );
        let options = app.level_up_metamagic_candidates();
        assert_eq!(options.len(), 8);
        let first = options[0].id.clone();
        let second = options[1].id.clone();
        app.update(crate::action::UiAction::Confirm);
        app.update(crate::action::UiAction::MoveDown);
        app.update(crate::action::UiAction::Confirm);
        assert_eq!(
            app.level_up.as_ref().unwrap().selection.new_metamagic,
            vec![first.clone(), second.clone()]
        );
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().classes[0].level,
            2,
            "Metamagic choices remain staged until Review is confirmed"
        );

        app.update(crate::action::UiAction::CycleSelectionMode);
        assert_eq!(
            app.level_up.as_ref().map(|workflow| workflow.mode),
            Some(LevelUpMode::Review)
        );
        app.update(crate::action::UiAction::Confirm);

        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.classes[0].level, 3);
        assert_eq!(
            character.selections[&ContentId::new("ww.category.metamagic").unwrap()],
            vec![first, second]
        );
        assert!(
            app.engine
                .state()
                .event_log
                .iter()
                .any(|event| matches!(event, GameEvent::CharacterLeveledUp { .. }))
        );
        assert_eq!(app.screen, Screen::Story);

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    fn level_up_screen_stages_ruleset_defined_feature_choices() {
        let (mut app, save_dir) = level_up_fixture(1);
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        let category_id = ContentId::new("test.category.school-choice").expect("valid category ID");
        let option_id = ContentId::new("test.school.charms").expect("valid option ID");
        let alternate_option_id =
            ContentId::new("test.school.jinxes").expect("valid alternate option ID");
        let class_id = ContentId::new("ww.casting.willpower").expect("valid class ID");
        let profile = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id == class_id)
            .expect("Willpower should have a magic profile");
        profile.class_progression[1]
            .feature_choices
            .push(LevelUpChoiceGrant {
                category: category_id.clone(),
                prerequisites: Vec::new(),
                required_when: None,
                minimum: 1,
                maximum: 1,
                spell_level: None,
            });
        campaign
            .ruleset
            .catalog
            .creation_categories
            .push(CreationCategoryDefinition {
                id: category_id.clone(),
                title: "School of Magic".to_owned(),
                kind: CharacterChoiceKind::Subclass,
                minimum: 0,
                maximum: 1,
                options: vec![option_id.clone(), alternate_option_id.clone()],
            });
        campaign
            .ruleset
            .catalog
            .options
            .push(CharacterOptionDefinition {
                id: alternate_option_id,
                category: category_id.clone(),
                title: "Jinxes".to_owned(),
                description: "Another school choice keeps this a manual selection fixture."
                    .to_owned(),
                details: Vec::new(),
                prerequisites: Vec::new(),
                effects: Vec::new(),
                features: Vec::new(),
                values: std::collections::BTreeMap::new(),
                metamagic: None,
            });
        campaign
            .ruleset
            .catalog
            .options
            .push(CharacterOptionDefinition {
                id: option_id.clone(),
                category: category_id.clone(),
                title: "Charms".to_owned(),
                description: "A school choice used by this UI fixture.".to_owned(),
                details: Vec::new(),
                prerequisites: Vec::new(),
                effects: Vec::new(),
                features: Vec::new(),
                values: std::collections::BTreeMap::new(),
                metamagic: None,
            });
        app.engine = campaign_engine(app.engine.state().clone(), &campaign)
            .expect("campaign engine should load with the feature-choice grant");
        app.campaign = Some(campaign);

        app.open_level_up();
        assert!(
            app.level_up_modes()
                .contains(&LevelUpMode::FeatureChoices(0))
        );
        app.level_up.as_mut().unwrap().mode = LevelUpMode::FeatureChoices(0);
        assert_eq!(app.level_up_feature_choice_candidates()[0].id, option_id);
        app.confirm_level_up_selection();

        let workflow = app.level_up.as_ref().expect("level-up draft remains open");
        assert_eq!(
            workflow.selection.new_feature_choices[&category_id],
            vec![option_id]
        );
        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.classes[0].level, 1);
        assert!(!character.selections.contains_key(&category_id));

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the level-up test covers gated choices, candidate filtering, and derived skill values"
    )]
    fn survivalist_level_up_requires_and_applies_its_skill_choices() {
        let (mut app, save_dir) =
            level_up_fixture_for_class(9, "ww.casting.willpower", Some("ww.school.magizoology"));
        let campaign = app.campaign.take().unwrap();
        let profile = campaign
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == ContentId::new("ww.casting.willpower").unwrap())
            .unwrap();
        let metamagic_category = profile.metamagic_category.as_ref().unwrap().clone();
        let metamagic = campaign
            .ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id == metamagic_category)
            .unwrap()
            .options
            .iter()
            .take(usize::from(
                profile.progression_at(9).unwrap().metamagic_options,
            ))
            .cloned()
            .collect::<Vec<_>>();
        let mut state = app.engine.state().clone();
        state
            .character
            .as_mut()
            .unwrap()
            .selections
            .insert(metamagic_category, metamagic);
        app.engine = campaign_engine(state, &campaign).unwrap();
        app.campaign = Some(campaign);
        let school_category = ContentId::new("ww.category.school_feature_level_10").unwrap();
        let proficiency_category =
            ContentId::new("ww.category.survivalist_skill_proficiency").unwrap();
        let expertise_category = ContentId::new("ww.category.survivalist_skill_expertise").unwrap();
        let survivalist = ContentId::new("ww.school_feature.magizoology.survivalist").unwrap();
        let herbology_proficiency = ContentId::new("ww.survivalist.proficiency.herbology").unwrap();
        let herbology_expertise = ContentId::new("ww.survivalist.expertise.herbology").unwrap();

        app.open_level_up();
        assert!(app.level_up.is_some(), "{:?}", app.level_up_message);
        assert_eq!(app.level_up_feature_choice_minimum(1), 0);
        app.level_up
            .as_mut()
            .unwrap()
            .selection
            .new_feature_choices
            .insert(school_category, vec![survivalist.clone()]);
        assert_eq!(app.level_up_feature_choice_minimum(1), 1);

        app.level_up.as_mut().unwrap().mode = LevelUpMode::FeatureChoices(1);
        let proficiency_candidates = app.level_up_feature_choice_candidates();
        assert_eq!(proficiency_candidates.len(), 2);
        assert!(
            proficiency_candidates
                .iter()
                .any(|option| option.id == herbology_proficiency)
        );
        app.level_up
            .as_mut()
            .unwrap()
            .selection
            .new_feature_choices
            .insert(
                proficiency_category.clone(),
                vec![herbology_proficiency.clone()],
            );
        assert_eq!(app.level_up_feature_choice_minimum(2), 1);

        app.level_up.as_mut().unwrap().mode = LevelUpMode::FeatureChoices(2);
        let expertise_candidates = app.level_up_feature_choice_candidates();
        assert_eq!(expertise_candidates.len(), 1);
        assert_eq!(expertise_candidates[0].id, herbology_expertise);

        let campaign = app.campaign.as_ref().unwrap();
        let mut character = app.engine.state().character.clone().unwrap();
        character
            .abilities
            .insert(ContentId::new("core.ability.intelligence").unwrap(), 12);
        for (category, option_id) in [
            (
                ContentId::new("ww.category.school_feature_level_10").unwrap(),
                survivalist,
            ),
            (proficiency_category, herbology_proficiency),
            (expertise_category, herbology_expertise),
        ] {
            let option = campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id == option_id && option.category == category)
                .expect("the selected Survivalist option should exist");
            apply_option(&mut character, option, &campaign.ruleset.catalog)
                .expect("the sequential Survivalist choice should apply");
        }
        let derived = derive_character(&character, &campaign.ruleset.catalog)
            .expect("Survivalist skill modifiers should derive");
        assert_eq!(
            derived.skill_modifiers[&ContentId::new("ww.skill.herbology").unwrap()],
            9
        );
        assert_eq!(
            derived.skill_modifiers[&ContentId::new("ww.skill.survival").unwrap()],
            0
        );

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    fn shop_screen_fixture() -> (App, ContentId, ContentId, PathBuf) {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_new_pack(&pack).expect("demo campaign should load");
        let save_dir = temporary_save_dir();
        let item_id = ContentId::new("test.item.shop-screen-potion").expect("valid item ID");
        let shop_id = ContentId::new("academy.shop.runtime.fixture").expect("valid shop ID");
        let other_shop_id = ContentId::new("academy.shop.other.fixture").expect("valid shop ID");
        let location = ContentId::new("academy.location.lantern-row").expect("valid location ID");
        let other_location =
            ContentId::new("academy.location.common-room").expect("valid location ID");
        let engine = {
            let campaign = app.campaign.as_mut().expect("campaign should be loaded");
            campaign.root = save_dir.clone();
            campaign.ruleset.catalog.items.push(ItemDefinition {
                id: item_id.clone(),
                title: "Pocket Potion".to_owned(),
                kind: ItemKind::Consumable,
                description: "A test potion sold by the fixture shop.".to_owned(),
                tags: std::collections::BTreeSet::new(),
                modifiers: std::collections::BTreeMap::new(),
                use_effects: std::collections::BTreeMap::new(),
                inventory: Some(InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(10),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                }),
                weapon_profile: None,
            });
            campaign.shops = ShopCatalog {
                shops: vec![
                    ShopDefinition {
                        id: shop_id.clone(),
                        title: "Lantern Row Apothecary".to_owned(),
                        location: location.clone(),
                        products: vec![ShopProductDefinition {
                            item: item_id.clone(),
                            stock: 3,
                            base_unit_price: Money::new(5).expect("valid base price"),
                            modifiers: PriceModifiers::default(),
                            buyback: Some(BuybackDefinition {
                                base_unit_price: Money::new(2).expect("valid buyback price"),
                                modifiers: PriceModifiers::default(),
                            }),
                        }],
                    },
                    ShopDefinition {
                        id: other_shop_id,
                        title: "Common Room Shop".to_owned(),
                        location: other_location,
                        products: vec![ShopProductDefinition {
                            item: item_id.clone(),
                            stock: 10,
                            base_unit_price: Money::new(1).expect("valid base price"),
                            modifiers: PriceModifiers::default(),
                            buyback: None,
                        }],
                    },
                ],
            };
            let mut state = initial_game_state(campaign).expect("shop state should be installed");
            state.money = Money::new(100).expect("wallet is non-negative");
            state.inventory = Inventory::new(10);
            state.world = Some(storyforge_core::WorldState::new(location, true, Vec::new()));
            campaign_engine(state, campaign).expect("campaign engine should build")
        };
        app.engine = engine;
        app.screen = Screen::Story;
        (app, item_id, shop_id, save_dir)
    }

    #[test]
    fn academy_apothecary_supports_buy_equip_brew_and_sell() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture(1);
        app.initialize_world();
        assert_eq!(app.engine.state().money.minor_units(), 12);
        assert_eq!(app.engine.state().inventory.capacity_slots(), 12);

        app.select_focus(Focus::Actions);
        let recipe_choice = app
            .visible_choices()
            .iter()
            .position(|choice| choice.id == "copy-mending-tonic-recipe")
            .unwrap();
        for _ in 0..recipe_choice {
            app.update(UiAction::MoveDown);
        }
        app.update(UiAction::Confirm);
        assert_eq!(app.known_crafting_recipes().len(), 1);
        app.update(UiAction::OpenShop);
        assert!(
            app.shop_entries().is_empty(),
            "the apothecary is at Lantern Row"
        );
        app.update(UiAction::Back);
        travel_to_academy_location(&mut app, "academy.location.lantern-row");

        app.update(UiAction::OpenShop);
        for item in ["brewing-kit", "clean-water", "common-herb", "ward-pin"] {
            select_apothecary_item(&mut app, item);
            app.update(UiAction::Confirm);
        }
        assert_eq!(app.engine.state().money.minor_units(), 1);
        app.update(UiAction::Back);
        equip_academy_ward_pin(&mut app);

        let start = app
            .engine
            .state()
            .world
            .as_ref()
            .unwrap()
            .clock
            .total_minutes;
        app.update(UiAction::OpenCrafting);
        app.update(UiAction::Confirm);
        assert_eq!(
            app.engine
                .state()
                .world
                .as_ref()
                .unwrap()
                .clock
                .total_minutes,
            start + 30
        );
        let tonic = ContentId::new("academy.item.mending-tonic").unwrap();
        let inventory = &app.engine.state().inventory;
        assert!(
            inventory.stacks().is_empty(),
            "the recipe spends both ingredients"
        );
        assert!(
            inventory
                .unique_items()
                .values()
                .any(|item| item.definition_id == tonic)
        );
        app.update(UiAction::Back);
        app.update(UiAction::OpenShop);
        app.update(UiAction::CycleSelectionMode);
        select_apothecary_item(&mut app, "mending-tonic");
        app.update(UiAction::Confirm);
        assert_eq!(app.engine.state().money.minor_units(), 2);
        let shop = ContentId::new("academy.shop.lantern-apothecary").unwrap();
        assert_eq!(app.engine.state().shops[&shop].stock(&tonic), Some(1));
        app.update(UiAction::Back);
        travel_to_academy_location(&mut app, "academy.location.grounds");
        app.update(UiAction::OpenShop);
        assert!(app.shop_entries().is_empty());

        let saved = super::load_save(app.campaign.as_ref().unwrap()).unwrap();
        assert!(!saved.needs_rewrite);
        assert_eq!(saved.envelope.unwrap().payload.game, *app.engine.state());
        fs::remove_dir_all(save_dir).unwrap();
    }

    fn travel_to_academy_location(app: &mut App, location: &str) {
        use crate::action::UiAction;

        app.update(UiAction::OpenMap);
        let routes = app.available_routes();
        let destination = routes
            .iter()
            .position(|route| route.to.as_str() == location)
            .unwrap();
        let distance = routes[destination].distance;
        for _ in 0..destination {
            app.update(UiAction::MoveDown);
        }
        app.update(UiAction::Confirm);
        for _ in 0..distance {
            app.update(UiAction::AdvanceJourney);
        }
        assert_eq!(
            app.engine
                .state()
                .world
                .as_ref()
                .unwrap()
                .current_location
                .as_str(),
            location
        );
        app.update(UiAction::Back);
    }

    fn select_apothecary_item(app: &mut App, slug: &str) {
        let item = ContentId::new(format!("academy.item.{slug}")).unwrap();
        app.shop_selected = app
            .shop_entries()
            .iter()
            .position(|entry| entry.item_id == item)
            .unwrap();
    }

    fn equip_academy_ward_pin(app: &mut App) {
        use crate::action::UiAction;

        fn armor_class(app: &App) -> i32 {
            let state = app.engine.state();
            let catalog = &app.campaign.as_ref().unwrap().ruleset.catalog;
            let derived = storyforge_core::derive_character_with_equipment(
                state.character.as_ref().unwrap(),
                catalog,
                &state.inventory,
                &state.equipment,
            )
            .unwrap();
            derived.values[&ContentId::new("core.derived.armor_class").unwrap()]
        }
        let before = armor_class(app);
        app.update(UiAction::OpenInventory);
        app.inventory_selected = app
            .inventory_entries()
            .iter()
            .position(|entry| entry.definition_id.as_str() == "academy.item.ward-pin")
            .unwrap();
        app.update(UiAction::Confirm);
        assert_eq!(armor_class(app), before + 1);
        app.update(UiAction::Back);
    }

    #[test]
    fn shop_screen_uses_root_buy_and_sell_commands_at_the_current_location() {
        let (mut app, item_id, shop_id, save_dir) = shop_screen_fixture();

        app.update(crate::action::UiAction::OpenShop);
        assert_eq!(app.screen, Screen::Shop);
        assert_eq!(app.shop_entries().len(), 1);
        app.update(crate::action::UiAction::MoveRight);
        app.update(crate::action::UiAction::MoveRight);
        assert_eq!(app.shop_quantity, 3);
        assert_eq!(
            app.shop_quote_total(&app.shop_entries()[0]),
            Ok(Money::new(15).expect("valid quote total"))
        );

        app.update(crate::action::UiAction::Confirm);
        assert_eq!(app.engine.state().money, Money::new(85).unwrap());
        assert_eq!(
            app.engine.state().inventory.stacks().get(&item_id),
            Some(&3)
        );
        assert_eq!(
            app.engine
                .state()
                .shops
                .get(&shop_id)
                .unwrap()
                .stock(&item_id),
            Some(0)
        );

        app.update(crate::action::UiAction::CycleSelectionMode);
        assert_eq!(app.shop_mode, super::ShopMode::Sell);
        assert_eq!(app.shop_entries().len(), 1);
        app.update(crate::action::UiAction::Confirm);
        assert_eq!(app.engine.state().money, Money::new(87).unwrap());
        assert_eq!(
            app.engine.state().inventory.stacks().get(&item_id),
            Some(&2)
        );
        assert_eq!(
            app.engine
                .state()
                .shops
                .get(&shop_id)
                .unwrap()
                .stock(&item_id),
            Some(1)
        );

        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn spellbook_keeps_wands_and_wizards_spells_known_outside_rest_preparation() {
        let (mut app, _spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        app.update(crate::action::UiAction::OpenSpellbook);

        assert_eq!(app.screen, Screen::Spellbook);
        assert_eq!(app.spellbook_entries().len(), 1);
        app.update(crate::action::UiAction::Confirm);

        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells,
            Vec::<ContentId>::new()
        );
        assert!(
            app.creation_message
                .as_deref()
                .is_some_and(|message| message.contains("uses spells known"))
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn spellbook_confirms_flexible_casting_for_each_wands_wizards_style() {
        for (class, points) in [
            ("ww.casting.willpower", 2),
            ("ww.casting.technique", 3),
            ("ww.casting.intellect", 2),
        ] {
            assert_spellbook_flexible_casting(class, points);
        }
    }

    fn assert_spellbook_flexible_casting(class: &str, points: i32) {
        let (mut app, save_dir) = level_up_fixture_for_class(2, class, None);
        let resource_id = ContentId::new("ww.resource.sorcery_points").unwrap();
        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        character.resources.insert(
            resource_id.clone(),
            CharacterResource {
                current: points,
                maximum: points,
            },
        );
        app.engine = campaign_engine(state, app.campaign.as_ref().unwrap())
            .expect("Flexible Casting test engine should build");
        app.update(crate::action::UiAction::OpenSpellbook);

        app.update(crate::action::UiAction::FlexibleCasting);

        assert!(app.flexible_casting_draft.is_some());
        assert!(
            app.spellbook_flexible_casting_status()
                .as_deref()
                .is_some_and(|status| status.contains("Create level 1 slot for 2 Sorcery Points"))
        );
        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource_id].current, points);
        assert!(character.spellcasting.temporary_slots.is_empty());

        app.update(crate::action::UiAction::Confirm);

        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource_id].current, points - 2);
        assert_eq!(character.spellcasting.temporary_slots, [(1, 1)].into());
        assert!(app.flexible_casting_draft.is_none());
        fs::remove_dir_all(save_dir).expect("temporary spellbook save should be removed");
    }

    #[test]
    fn prepared_spell_draft_cancels_cleanly_and_commits_with_one_long_rest() {
        use crate::action::UiAction;

        let (mut app, spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::Prepared { capacity: 1 },
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        app.update(UiAction::OpenSpellbook);
        app.update(UiAction::Confirm);
        assert!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells
                .is_empty()
        );
        app.update(UiAction::Rest);
        assert_eq!(app.screen, Screen::LongRest);
        app.update(UiAction::Confirm);
        assert_eq!(
            app.long_rest.as_ref().unwrap().spells,
            vec![spell_id.clone()]
        );
        assert_eq!(
            app.engine
                .state()
                .world
                .as_ref()
                .unwrap()
                .clock
                .total_minutes,
            0
        );
        app.update(UiAction::Back);
        assert_eq!(app.screen, Screen::Spellbook);
        assert!(app.long_rest.is_none());
        assert!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells
                .is_empty()
        );

        app.update(UiAction::Rest);
        app.update(UiAction::Confirm);
        app.update(UiAction::Rest);
        assert_eq!(app.screen, Screen::Spellbook);

        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells,
            vec![spell_id.clone()]
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(
            saved
                .payload
                .game
                .world
                .as_ref()
                .unwrap()
                .clock
                .total_minutes,
            480
        );
        assert_eq!(
            saved
                .payload
                .game
                .character
                .unwrap()
                .spellcasting
                .prepared_spells,
            vec![spell_id]
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn academy_spellbook_targets_protego_at_the_caster_only() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().expect("campaign should be loaded");
        let protego = ContentId::new("ww.spell.protego").expect("valid spell ID");
        let mut state = app.engine.state().clone();
        let spellcasting = &mut state
            .character
            .as_mut()
            .expect("character should be installed")
            .spellcasting;
        spellcasting.known_spells.push(protego.clone());
        spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == protego)
            .expect("Protego should appear in the spellbook");
        app.update(UiAction::CastSpell);

        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        assert!(!app.spellbook_can_cycle_cast_target());
        fs::remove_dir_all(save_dir).expect("temporary spellbook save should be removed");
    }

    #[test]
    fn spellbook_cast_is_previewed_then_applied_through_the_root_engine() {
        let (mut app, _spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);

        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        let resource = ContentId::new("test.resource.focus").expect("valid resource ID");
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().resources[&resource].current,
            0
        );
        assert!(
            app.spellbook_cast_preview_text()
                .as_deref()
                .is_some_and(|preview| preview.contains("Restore 1 of test.resource.focus"))
        );

        app.update(crate::action::UiAction::Confirm);

        assert!(
            !app.spellbook_casting(),
            "cast was rejected: {:?}",
            app.creation_message
        );
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().resources[&resource].current,
            1
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            0
        );
        assert!(
            app.creation_message
                .as_deref()
                .is_some_and(|message| message.contains("Spell cast resolved"))
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn expelliarmus_spellbook_cycles_held_object_direction_and_previews_distance() {
        let (mut app, spell_id, object_ids, save_dir) = spellbook_expelliarmus_fixture();
        app.update(crate::action::UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == spell_id)
            .expect("Expelliarmus should appear in the spellbook");
        app.update(crate::action::UiAction::CastSpell);

        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_held_object, None);
        app.update(crate::action::UiAction::CycleConditionCureNext);
        app.update(crate::action::UiAction::CycleConditionCureNext);
        assert_eq!(
            app.spellbook_cast_held_object.as_ref(),
            Some(&object_ids[1])
        );

        app.cycle_spellbook_cast_slot(1);
        assert_eq!(app.spellbook_cast_slot, Some(3));
        app.update(crate::action::UiAction::CycleSelectionMode);
        assert_eq!(
            app.spellbook_cast_drop_direction,
            Some(storyforge_core::DuelObjectDirection::North)
        );
        assert!(
            app.spellbook_condition_cure_summary()
                .is_some_and(|summary| summary.contains("Drop: Spellbook; North"))
        );
        assert!(
            app.spellbook_cast_preview_text()
                .is_some_and(|preview| preview.contains("Drop distance at this slot: 20 feet."))
        );

        fs::remove_dir_all(save_dir).expect("temporary spellbook save should be removed");
    }

    #[test]
    fn capto_spellbook_selects_and_targets_the_chosen_opponent_object() {
        let (mut app, spell_id, object_ids, save_dir) = spellbook_expelliarmus_fixture();
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("fixture spell should exist");
        spell.title = "Capto".to_owned();
        spell.level = 0;
        spell.casting.targets = storyforge_core::SpellTargets::OpponentWithin { feet: 5 };
        spell.effects = vec![SpellEffect::ProtectHeldObjectAgainstDisarm { rounds: 100 }];
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(30));
        state
            .combat
            .as_mut()
            .and_then(|combat| combat.setup.opponent.as_mut())
            .expect("duel opponent should be configured")
            .distance_feet = 5;
        app.engine = campaign_engine(state, &campaign).expect("Capto fixture should build");
        app.campaign = Some(campaign);

        app.update(crate::action::UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == spell_id)
            .expect("Capto should appear in the spellbook");
        app.update(crate::action::UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_held_object, None);
        assert!(
            app.spellbook_condition_cure_summary()
                .is_some_and(|summary| summary.contains("Choose a held object"))
        );

        app.update(crate::action::UiAction::CycleConditionCureNext);
        app.update(crate::action::UiAction::CycleConditionCureNext);
        assert_eq!(
            app.spellbook_cast_held_object.as_ref(),
            Some(&object_ids[1])
        );
        assert!(
            app.spellbook_condition_cure_summary()
                .is_some_and(|summary| summary.contains("Protect: Spellbook")
                    && summary.contains("Advantage against nonmagical Disarm"))
        );
        let resolution = app
            .spellbook_cast_preview()
            .expect("Capto preview should resolve");
        assert!(matches!(
            app.spellbook_cast_command(spell_id, &resolution),
            GameCommand::CastSpellAtTargetWithAdjustments {
                held_object_target: Some(object_id),
                ..
            } if object_id == object_ids[1]
        ));
        fs::remove_dir_all(save_dir).expect("temporary spellbook save should be removed");
    }

    #[test]
    fn conjunctivia_spell_preview_explains_vulnerability_and_ending_save() {
        let effect = SpellEffect::RangedSpellAttack {
            on_hit: vec![
                SpellEffect::Damage {
                    dice: vec![storyforge_core::DiceGroup { count: 4, sides: 8 }],
                    damage_type: ContentId::new("ww.damage.necrotic").unwrap(),
                    double_damage_to_magic_resistance: true,
                },
                SpellEffect::ApplyCondition {
                    condition: ContentId::new("ww.condition.conjunctivia").unwrap(),
                    rounds: 10,
                    ends_on_save: Some(ContentId::new("core.ability.constitution").unwrap()),
                    save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                    damage_at_target_turn_end: None,
                    target_duration_overrides: Vec::new(),
                },
            ],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains("4d8 ww.damage.necrotic damage"));
        assert!(preview.contains("double this damage against opponents with magical resistance"));
        assert!(preview.contains("ww.condition.conjunctivia for 10 rounds"));
        assert!(preview.contains("constitution save against spell save DC at the end of its turn"));
    }

    #[test]
    fn immobulus_spell_preview_explains_scope_pool_and_upcasting() {
        let effect = SpellEffect::HitPointBudgetAreaCondition {
            radius_feet: 15,
            include_caster: false,
            dice: vec![storyforge_core::DiceGroup {
                count: 7,
                sides: 10,
            }],
            dice_per_slot_above_base: Some(storyforge_core::DiceGroup {
                count: 2,
                sides: 10,
            }),
            condition: ContentId::new("ww.condition.immobulus").unwrap(),
            rounds: 1,
            rounds_per_two_slots_above_base: 1,
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains("7d10 + 2d10 per slot above base"));
        assert!(preview.contains("15-ft area in front of the caster, nearest first"));
        assert!(preview.contains("+1 per two slot levels above base"));
        assert!(preview.contains("Extra creatures and objects are not modeled"));
    }

    #[test]
    fn dispel_spell_preview_shows_required_school() {
        let effect = SpellEffect::DispelSpell {
            automatic_spell_level: 2,
            excludes_transfiguration: false,
            required_school: Some("Transfiguration".to_owned()),
            automatic_success_feature: None,
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains("only Transfiguration"));
    }

    #[test]
    fn condition_spell_preview_uses_configured_start_of_turn_save_timing() {
        let effect = SpellEffect::ApplyCondition {
            condition: ContentId::new("ww.condition.digitus-wibbly").unwrap(),
            rounds: 10,
            ends_on_save: Some(ContentId::new("core.ability.dexterity").unwrap()),
            save_timing: storyforge_core::ConditionSaveTiming::StartOfTurn,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains("ww.condition.digitus-wibbly for 10 rounds"));
        assert!(preview.contains("dexterity save against spell save DC at the start of its turn"));
    }

    #[test]
    fn condition_spell_preview_explains_action_cost_for_ending_save() {
        let effect = SpellEffect::ApplyCondition {
            condition: ContentId::new("ww.condition.tarantallegra").unwrap(),
            rounds: 10,
            ends_on_save: Some(ContentId::new("core.ability.wisdom").unwrap()),
            save_timing: storyforge_core::ConditionSaveTiming::SpendAction,
            damage_at_target_turn_end: None,
            target_duration_overrides: Vec::new(),
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains("wisdom save against spell save DC by spending an action"));
    }

    #[test]
    fn save_for_half_preview_includes_casting_modifier_damage() {
        let effect = SpellEffect::SavingThrow {
            ability: ContentId::new("core.ability.dexterity").unwrap(),
            on_success: vec![SpellEffect::CastingAbilityDamage {
                dice: vec![storyforge_core::DiceGroup { count: 1, sides: 8 }],
                damage_type: ContentId::new("ww.damage.piercing").unwrap(),
                ability_modifier_multiplier: 1,
                double_damage_to_magic_resistance: false,
            }],
            on_failure: vec![SpellEffect::Damage {
                dice: vec![storyforge_core::DiceGroup { count: 1, sides: 8 }],
                damage_type: ContentId::new("ww.damage.piercing").unwrap(),
                double_damage_to_magic_resistance: false,
            }],
            half_damage_on_success: true,
            upcast: Vec::new(),
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains(
            "Half of (1d8 ww.damage.piercing damage + 1× spellcasting ability modifier)"
        ));
    }

    #[test]
    fn delayed_damage_preview_tracks_the_save_outcome() {
        let damage = SpellEffect::Damage {
            dice: vec![storyforge_core::DiceGroup {
                count: 10,
                sides: 6,
            }],
            damage_type: ContentId::new("ww.damage.slashing").unwrap(),
            double_damage_to_magic_resistance: false,
        };
        let wound = SpellEffect::ApplyCondition {
            condition: ContentId::new("ww.condition.sectumsempra").unwrap(),
            rounds: 1,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            damage_at_target_turn_end: Some(storyforge_core::SpellDelayedDamage {
                dice: vec![storyforge_core::DiceGroup { count: 5, sides: 6 }],
                damage_type: ContentId::new("ww.damage.slashing").unwrap(),
            }),
            target_duration_overrides: Vec::new(),
        };
        let effect = SpellEffect::SavingThrow {
            ability: ContentId::new("core.ability.constitution").unwrap(),
            on_success: vec![damage.clone(), wound.clone()],
            on_failure: vec![damage, wound],
            half_damage_on_success: true,
            upcast: Vec::new(),
        };

        let preview = super::spell_effect_preview(&effect);

        assert!(preview.contains("on failure: Deal 10d6 ww.damage.slashing damage"));
        assert!(preview.contains("deal 5d6 slashing damage at the end of the target's next turn"));
        assert!(preview.contains("on success: Half of 10d6 ww.damage.slashing damage"));
        assert!(
            preview
                .contains("deal half of 5d6 slashing damage at the end of the target's next turn")
        );
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test covers spellbook upcasting, per-arrow damage, save, and resume"
    )]
    #[test]
    fn academy_spellbook_casts_upcast_sagittario_with_separate_arrows_and_resumes() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 150,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        state
            .player_character
            .as_mut()
            .unwrap()
            .abilities
            .intelligence = 16;
        let sagittario = ContentId::new("ww.spell.sagittario").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(sagittario.clone());
        spellcasting.slots.clear();
        for slot in [1, 2] {
            spellcasting.slots.insert(
                slot,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == sagittario)
            .expect("Sagittario should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let base_preview = app.spellbook_cast_preview_text().unwrap();
        assert!(base_preview.contains("1d8 ww.damage.piercing damage"));
        assert!(base_preview.contains("spellcasting ability modifier"));

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(2));
        let upcast_preview = app.spellbook_cast_preview_text().unwrap();
        assert_eq!(
            upcast_preview.matches("Make a ranged spell attack").count(),
            2
        );
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert_eq!(cast.applications.len(), 2);
        assert!(cast.applications.iter().all(|application| matches!(
            application,
            storyforge_core::SpellEffectApplication::RangedSpellAttack { .. }
        )));
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&2].current,
            0
        );

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(saved.payload.dice_log.len() >= 3);
        assert_eq!(
            saved
                .payload
                .game
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn spellbook_stages_learned_metamagic_until_cast_confirmation() {
        let (mut app, _spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        let metamagic = ContentId::new("ww.metamagic.empowered-spell").unwrap();
        let metamagic_category = ContentId::new("ww.category.metamagic").unwrap();
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        character.classes[0].level = 3;
        character
            .selections
            .insert(metamagic_category, vec![metamagic.clone()]);
        character.resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 3,
                maximum: 3,
            },
        );
        app.engine = campaign_engine(state, app.campaign.as_ref().unwrap())
            .expect("Metamagic test engine should build");
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);

        app.update(crate::action::UiAction::OpenMetamagicSelection);

        let candidate_index = app
            .learned_spellbook_metamagic()
            .iter()
            .position(|(option, _, _)| option == &metamagic)
            .expect("learned option should appear in the chooser");
        for _ in 0..candidate_index {
            app.update(crate::action::UiAction::MoveDown);
        }
        assert!(
            app.spellbook_metamagic_selection_text()
                .as_deref()
                .is_some_and(|text| text.contains("Empowered Spell"))
        );
        app.update(crate::action::UiAction::Confirm);

        assert!(app.spellbook_casting());
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().resources[&sorcery_points].current,
            3
        );
        assert!(
            app.spellbook_cast_metamagic_summary()
                .as_deref()
                .is_some_and(|summary| summary.contains("1 Sorcery Point"))
        );
        app.update(crate::action::UiAction::Back);
        assert!(
            app.spellbook_casting(),
            "closing the chooser keeps the cast staged"
        );
        app.update(crate::action::UiAction::Confirm);

        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&sorcery_points].current, 2);
        assert_eq!(
            character.resources[&ContentId::new("test.resource.focus").unwrap()].current,
            1
        );
        let resolution = app
            .engine
            .state()
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => cast.magic_events.iter().find_map(|event| {
                    if let MagicEvent::SpellCastResolved { resolution } = event {
                        Some(resolution)
                    } else {
                        None
                    }
                }),
                _ => None,
            });
        let resolution = resolution.expect("targeted cast should record its spell resolution");
        assert_eq!(resolution.metamagic_options, vec![metamagic]);
        assert_eq!(resolution.sorcery_points_spent, 1);
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn spellbook_stages_fierce_spell_and_spends_points_only_on_confirmation() {
        let (mut app, spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().classes[0].level = 3;
        state.character.as_mut().unwrap().resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 3,
                maximum: 3,
            },
        );
        let mut campaign = app.campaign.take().unwrap();
        campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .unwrap()
            .upcast
            .push(SpellUpcastStep {
                slot_level: 2,
                additional_effects: vec![SpellEffect::RestoreResource {
                    resource: ContentId::new("test.resource.focus").unwrap(),
                    amount: 1,
                }],
            });
        app.engine =
            campaign_engine(state, &campaign).expect("Fierce Spell test engine should build");
        app.campaign = Some(campaign);
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);

        app.update(crate::action::UiAction::CycleFierceSpellIncrease);

        assert_eq!(app.spellbook_cast_fierce_spell_level_increase, 1);
        assert!(
            app.spellbook_cast_fierce_spell_summary()
                .as_deref()
                .is_some_and(|summary| summary.contains("+1 spell level (2 Sorcery Points)"))
        );
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().resources[&sorcery_points].current,
            3
        );

        app.update(crate::action::UiAction::Confirm);

        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&sorcery_points].current, 1);
        assert_eq!(
            character.resources[&ContentId::new("test.resource.focus").unwrap()].current,
            2
        );
        let resolution = app
            .engine
            .state()
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => cast.magic_events.iter().find_map(|event| {
                    if let MagicEvent::SpellCastResolved { resolution } = event {
                        Some(resolution)
                    } else {
                        None
                    }
                }),
                _ => None,
            })
            .expect("cast should record its Fierce Spell resolution");
        assert_eq!(resolution.fierce_spell_level_increase, 1);
        assert_eq!(resolution.effective_spell_level(), 2);
        assert_eq!(resolution.sorcery_points_spent, 2);
        fs::remove_dir_all(save_dir).expect("temporary spellbook save should be removed");
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test covers staged cost, unchanged upcast effects, confirmation, and save reload"
    )]
    #[test]
    fn spellbook_stages_resistant_spell_without_upcasting_effects_and_saves_the_cast() {
        let (mut app, spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        character.classes[0].level = 3;
        character.spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 3,
                maximum: 3,
            },
        );
        let mut campaign = app.campaign.take().unwrap();
        campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .unwrap()
            .upcast
            .push(SpellUpcastStep {
                slot_level: 2,
                additional_effects: vec![SpellEffect::RestoreResource {
                    resource: ContentId::new("test.resource.focus").unwrap(),
                    amount: 1,
                }],
            });
        app.engine =
            campaign_engine(state, &campaign).expect("Resistant Spell test engine should build");
        app.campaign = Some(campaign);
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);

        assert!(app.spellbook_cast_resistant_spell_available());
        app.update(crate::action::UiAction::Rest);

        assert_eq!(app.spellbook_cast_resistant_spell_level_increase, 1);
        assert!(
            app.spellbook_cast_resistant_spell_summary()
                .as_deref()
                .is_some_and(
                    |summary| summary.contains("+1 defensive spell level (1 Sorcery Point)")
                )
        );
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().resources[&sorcery_points].current,
            3
        );
        assert_eq!(app.spellbook_cast_sorcery_point_cost(), Some(1));

        app.update(crate::action::UiAction::Confirm);

        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&sorcery_points].current, 2);
        assert_eq!(
            character.resources[&ContentId::new("test.resource.focus").unwrap()].current,
            1,
            "Resistant Spell must not apply slot-2 upcast effects to a slot-1 cast"
        );
        let resolution = app
            .engine
            .state()
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => cast.magic_events.iter().find_map(|event| {
                    if let MagicEvent::SpellCastResolved { resolution } = event {
                        Some(resolution)
                    } else {
                        None
                    }
                }),
                _ => None,
            })
            .expect("cast should record its Resistant Spell resolution");
        assert_eq!(resolution.effective_spell_level(), 1);
        assert_eq!(resolution.resistant_spell_level(), 2);
        assert_eq!(resolution.resistant_spell_level_increase, 1);
        assert_eq!(resolution.sorcery_points_spent, 1);

        let loaded = super::load_save(app.campaign.as_ref().unwrap())
            .expect("the confirmed cast should remain readable from the save");
        assert!(!loaded.needs_rewrite);
        let saved = loaded.envelope.unwrap();
        assert!(saved.payload.game.event_log.iter().any(|event| matches!(
            event,
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|magic_event| matches!(
                    magic_event,
                    MagicEvent::SpellCastResolved { resolution }
                        if resolution.resistant_spell_level_increase == 1
                ))
        )));
        fs::remove_dir_all(save_dir).expect("temporary spellbook save should be removed");
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks defensive condition metadata, deterministic replay, and save reload"
    )]
    #[test]
    fn spellbook_resistant_spell_records_its_defensive_level_on_conditions() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(5, "ww.casting.willpower", None);
        let campaign = app.campaign.take().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(5));
        let rictusempra = ContentId::new("ww.spell.rictusempra").unwrap();
        let character = state.character.as_mut().unwrap();
        if !character.spellcasting.known_spells.contains(&rictusempra) {
            character
                .spellcasting
                .known_spells
                .push(rictusempra.clone());
        }
        character.spellcasting.slots.clear();
        character.spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        character.resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 5,
                maximum: 5,
            },
        );
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);
        let replay_before = app.engine.state().clone();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == rictusempra)
            .expect("Rictusempra should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert_eq!(app.spellbook_cast_slot, Some(2));
        assert!(app.spellbook_cast_resistant_spell_available());
        app.update(UiAction::Rest);
        assert_eq!(app.spellbook_cast_resistant_spell_level_increase, 1);

        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert_eq!(
            state.character.as_ref().unwrap().resources[&sorcery_points].current,
            4
        );
        let resolution = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => cast.magic_events.iter().find_map(|event| {
                    if let MagicEvent::SpellCastResolved { resolution } = event {
                        Some(resolution)
                    } else {
                        None
                    }
                }),
                _ => None,
            })
            .expect("cast should record its defensive level for replay");
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the targeted cast should be recorded");
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::RangedSpellAttack {
                hit: true,
                on_hit,
                ..
            }] if on_hit.iter().any(|application| matches!(
                application,
                storyforge_core::SpellEffectApplication::ConditionsChanged {
                    target: CombatTarget::Enemy,
                    condition,
                    source_spell: Some(source_spell),
                    source_spell_level: Some(3),
                    ..
                } if condition.as_str() == "ww.condition.rictusempra"
                    && source_spell == &rictusempra
            ))
        ));
        assert_eq!(resolution.effective_spell_level(), 2);
        assert_eq!(resolution.resistant_spell_level(), 3);

        let new_events = &state.event_log[replay_before.event_log.len()..];
        let mut replayed = replay_before;
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            new_events,
            &InventoryRules::default(),
            &storyforge_core::LootRules::default(),
            &app.campaign.as_ref().unwrap().ruleset.catalog,
            &storyforge_core::MagicRules::default(),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);
        assert_eq!(replayed.rng_counter, state.rng_counter);

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(saved.payload.game.event_log.iter().any(|event| matches!(
            event,
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|magic_event| matches!(
                    magic_event,
                    MagicEvent::SpellCastResolved { resolution }
                        if resolution.resistant_spell_level() == 3
                ))
        )));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn spellbook_routes_story_flag_spells_through_the_magic_command() {
        let (mut app, _spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::SceneFlag {
                key: "spellbook.story.test".to_owned(),
                value: 1,
                add: false,
            },
        );
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert!(!app.spellbook_cast_targets_actor());

        app.update(crate::action::UiAction::Confirm);

        assert!(!app.spellbook_casting());
        assert_eq!(
            app.engine.state().flags.get("spellbook.story.test"),
            Some(&1)
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn spellbook_shows_the_north_direction_after_point_me_casts() {
        let (mut app, _spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::PointWandNorth,
        );
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert!(!app.spellbook_cast_targets_actor());
        assert!(
            app.spellbook_cast_preview_text()
                .is_some_and(|preview| preview.contains("Point the wand north"))
        );

        app.update(crate::action::UiAction::Confirm);

        assert!(!app.spellbook_casting());
        assert_eq!(
            app.creation_message.as_deref(),
            Some("Your wand points north.")
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn spellbook_explains_prior_incantato_when_the_wand_has_no_history() {
        let (mut app, _spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::PriorIncantato,
        );
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert!(!app.spellbook_cast_targets_actor());
        assert!(app.spellbook_cast_preview_text().is_some_and(|preview| {
            preview.contains("Reveal the recent spells cast by the currently used wand")
        }));

        app.update(crate::action::UiAction::Confirm);

        assert!(!app.spellbook_casting());
        assert_eq!(
            app.creation_message.as_deref(),
            Some("The wand has no prior spell to reveal.")
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn prior_incantato_feedback_uses_the_revealed_spell_title() {
        let (app, spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::PriorIncantato,
        );
        let previous_spell = ContentId::new("ww.spell.point-me").expect("valid spell ID");
        let events = [GameEvent::Magic(Box::new(vec![
            MagicEvent::SpellCastResolved {
                resolution: storyforge_core::SpellCastResolution {
                    spell: spell_id,
                    slot_level: None,
                    character_level: 1,
                    free_cast_resource: None,
                    metamagic_options: Vec::new(),
                    sorcery_point_resource: None,
                    sorcery_points_spent: 0,
                    fierce_spell_level_increase: 0,
                    resistant_spell_level_increase: 0,
                    heightened_first_save: false,
                    quickened_spell: false,
                    quickened_spell_action_cantrip_only: true,
                    prior_incantato_reveal: Some(previous_spell),
                    effects: vec![SpellEffect::PriorIncantato],
                },
            },
        ]))];

        assert_eq!(
            app.spell_cast_prior_incantato_message(&events).as_deref(),
            Some("A ghostly echo reveals Point Me.")
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn spellbook_uses_a_signature_cast_before_slots_and_can_switch_modes() {
        let (mut app, _, save_dir) = spellbook_fixture(
            SpellPreparation::KnownSpells,
            true,
            SpellEffect::SceneFlag {
                key: "spellbook.signature.test".to_owned(),
                value: 1,
                add: false,
            },
        );
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        let spell = ContentId::new("ww.spell.deprimo").expect("valid spell ID");
        let category = ContentId::new("ww.category.signature_spells").expect("valid category ID");
        let option = campaign
            .ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id == spell)
            .expect("Signature Spell option should exist");
        let resource = option
            .effects
            .iter()
            .find_map(|effect| match effect {
                storyforge_core::AtomicEffect::GrantFreeSpellCast { resource, .. } => {
                    Some(resource.clone())
                }
                _ => None,
            })
            .expect("Signature Spell should grant a free-cast resource");
        let definition = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|definition| definition.id == spell)
            .expect("Signature Spell definition should exist");
        definition.casting = storyforge_core::SpellCasting::default();
        definition.effects = vec![SpellEffect::SceneFlag {
            key: "spellbook.signature.test".to_owned(),
            value: 1,
            add: false,
        }];

        let mut state = app.engine.state().clone();
        let character = state
            .character
            .as_mut()
            .expect("fixture character should exist");
        character.classes[0].level = 20;
        character.spellcasting.known_spells = vec![spell.clone()];
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.selections.insert(category, vec![spell.clone()]);
        character.resources.insert(
            resource.clone(),
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, &campaign).expect("campaign engine should build");
        app.campaign = Some(campaign);
        app.screen = Screen::Story;

        app.update(crate::action::UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|entry| entry.id == spell)
            .expect("Signature Spell should appear in the spellbook");
        app.update(crate::action::UiAction::CastSpell);

        assert_eq!(app.spellbook_cast_free_resource, Some(resource.clone()));
        assert_eq!(app.spellbook_cast_slot, Some(3));
        app.update(crate::action::UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_free_resource, None);
        app.update(crate::action::UiAction::MoveLeft);
        assert_eq!(app.spellbook_cast_free_resource, Some(resource.clone()));
        app.update(crate::action::UiAction::Confirm);

        let character = app.engine.state().character.as_ref().unwrap();
        assert_eq!(character.resources[&resource].current, 0);
        assert_eq!(character.spellcasting.slots[&3].current, 1);
        assert_eq!(
            app.engine.state().flags.get("spellbook.signature.test"),
            Some(&1)
        );
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
    }

    #[test]
    fn character_and_inventory_sidebars_are_mutually_exclusive() {
        let mut app = App {
            screen: Screen::Story,
            ..App::default()
        };

        app.update(crate::action::UiAction::ToggleInventory);
        assert!(app.inventory_open);
        assert!(!app.character_open);

        app.update(crate::action::UiAction::OpenCharacter);
        assert!(app.character_open);
        assert!(!app.inventory_open);

        app.update(crate::action::UiAction::ToggleInventory);
        assert!(!app.character_open);
        assert!(app.inventory_open);
    }

    #[test]
    fn crafting_screen_opens_and_returns_to_story_without_mutation() {
        let mut app = App {
            screen: Screen::Story,
            ..App::default()
        };
        let before = app.engine.state().clone();

        app.update(crate::action::UiAction::OpenCrafting);

        assert_eq!(app.screen, Screen::Crafting);
        assert_eq!(app.focus, Focus::Actions);
        assert_eq!(app.engine.state(), &before);

        app.update(crate::action::UiAction::Back);

        assert_eq!(app.screen, Screen::Story);
        assert_eq!(app.engine.state(), &before);
    }

    #[test]
    fn academy_flawed_tonic_heals_and_keeps_nausea_until_the_next_scene() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture(1);
        app.initialize_world();
        app.engine.dispatch(GameCommand::InstallCharacter {
            character: Box::new(crate::headless_character(2)),
        });
        let tonic = ContentId::new("academy.item.mending-tonic").unwrap();
        app.engine.dispatch(GameCommand::Item(Box::new(
            storyforge_core::ItemCommand::AddUniqueItem {
                definition: tonic,
                charges: None,
                quality: ItemQuality::Flawed,
                custom_name: None,
            },
        )));
        app.update(UiAction::OpenInventory);
        let entry = &app.inventory_entries()[app.inventory_selected];
        assert!(entry.use_effect.is_some());
        app.update(UiAction::Confirm);
        let state = app.engine.state();
        assert!((3..=6).contains(&state.player_character.as_ref().unwrap().hp));
        assert!(state.inventory.unique_items().is_empty());
        assert!(
            state
                .scene_conditions
                .values()
                .any(|title| title == "Nauseous")
        );
        let campaign = app.campaign.as_ref().unwrap();
        let saved = super::load_save(campaign).unwrap().envelope.unwrap();
        assert_eq!(saved.payload.game.scene_conditions, state.scene_conditions);
        assert_eq!(saved.payload.dice_log.len(), 1);
        assert_eq!(saved.payload.game.rng_counter, 1);

        app.engine = campaign_engine(saved.payload.game, campaign).unwrap();
        app.update(UiAction::Back);
        app.update(UiAction::Confirm);
        assert_ne!(
            app.engine.state().active_scene.as_str(),
            "academy.scene.arrival"
        );
        assert!(app.engine.state().scene_conditions.is_empty());
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_episkey_and_resumes_the_bonus_action() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let episkey = ContentId::new("ww.spell.episkey").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(episkey.clone());
        spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 2,
            },
        );
        spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).unwrap();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == episkey)
            .unwrap();
        app.update(UiAction::CastSpell);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        assert!(!app.spellbook_can_cycle_cast_target());
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("2d4 + casting ability modifier")
        );
        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(3));
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("4d4 + casting ability modifier")
        );

        app.update(UiAction::Confirm);
        let state = app.engine.state();
        assert!(state.player_character.as_ref().unwrap().hp > 1);
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&1].current,
            1
        );
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&3].current,
            0
        );
        assert_eq!(state.combat.as_ref().unwrap().round, 1);
        assert!(state.combat.as_ref().unwrap().bonus_spell_limits_action);
        let campaign = app.campaign.as_ref().unwrap();
        let saved = super::load_save(campaign).unwrap().envelope.unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert_eq!(saved.payload.game.player_character, state.player_character);
        assert_eq!(saved.payload.dice_log.len(), 1);
        assert_eq!(
            saved.payload.dice_log[0].request.dice,
            [DiceGroup { count: 4, sides: 4 }]
        );
        let resumed_engine = campaign_engine(saved.payload.game, campaign).unwrap();
        let resumed_state = resumed_engine.state();
        assert_eq!(resumed_state.combat.as_ref().unwrap().round, 1);
        assert!(
            resumed_state
                .combat
                .as_ref()
                .unwrap()
                .bonus_spell_limits_action
        );
        assert_eq!(
            resumed_state.character.as_ref().unwrap().spellcasting.slots[&3].current,
            0
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the playthrough checks Quickened Spell preview, action economy, replay, and save state"
    )]
    #[test]
    fn academy_spellbook_quickens_an_action_spell_and_keeps_the_turn_open() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let ruleset_catalog = app.campaign.as_ref().unwrap().ruleset.catalog.clone();
        let mut state = app.engine.state().clone();
        let mut setup = app
            .campaign
            .as_ref()
            .unwrap()
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should define a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.constitution").unwrap(), 0);
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 5,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(30));

        let expulso = ContentId::new("ww.spell.expulso").unwrap();
        let stupefy = ContentId::new("ww.spell.stupefy").unwrap();
        let quickened = ContentId::new("ww.metamagic.quickened-spell").unwrap();
        let category = ContentId::new("ww.category.metamagic").unwrap();
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        let character = state.character.as_mut().unwrap();
        character
            .spellcasting
            .known_spells
            .extend([expulso.clone(), stupefy.clone()]);
        character
            .selections
            .insert(category, vec![quickened.clone()]);
        character.resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 2,
                maximum: 3,
            },
        );
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 2,
            },
        );
        let replay_base = state.clone();
        let replay_event_count = state.event_log.len();
        app.engine = campaign_engine(state, app.campaign.as_ref().unwrap()).unwrap();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == expulso)
            .expect("Expulso should appear in the spellbook");
        app.update(UiAction::CastSpell);
        app.spellbook_cast_metamagic_options.push(quickened);
        assert!(
            app.spellbook_cast_metamagic_summary()
                .is_some_and(|summary| summary.contains("Quickened Spell (2 Sorcery Points)"))
        );
        assert!(
            app.spellbook_cast_preview_text()
                .is_some_and(|preview| preview.contains("1 Bonus Action (Quickened Spell)"))
        );
        app.update(UiAction::Confirm);

        let state = app.engine.state().clone();
        let combat = state.combat.as_ref().unwrap();
        assert_eq!(combat.round, 1);
        assert!(
            combat.bonus_action_used,
            "last event: {:?}; message: {:?}",
            state.event_log.last(),
            app.creation_message
        );
        assert!(combat.bonus_spell_limits_action);
        assert_eq!(
            state.character.as_ref().unwrap().resources[&sorcery_points].current,
            0
        );
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&3].current,
            0
        );

        let replay_events = state.event_log[replay_event_count..].to_vec();
        let mut replayed = replay_base;
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            &replay_events,
            &InventoryRules::default(),
            &storyforge_core::LootRules::default(),
            &ruleset_catalog,
            &storyforge_core::MagicRules::default(),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);

        let rejected = app.engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: stupefy,
            slot_level: Some(2),
            character_level: 3,
            target: CombatTarget::Enemy,
        });
        assert!(matches!(
            rejected.as_slice(),
            [GameEvent::CommandRejected { reason }]
                if reason.contains("only a cantrip can be cast with an action")
        ));
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            1
        );

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    fn lightning_fast_wand_fixture() -> (
        App,
        PathBuf,
        storyforge_core::RulesetCatalog,
        ContentId,
        ContentId,
        ContentId,
        GameState,
        usize,
    ) {
        let (mut app, save_dir) =
            level_up_fixture_for_class(18, "ww.casting.intellect", Some("ww.school.charms"));
        let campaign = app.campaign.as_ref().unwrap();
        let ruleset_catalog = campaign.ruleset.catalog.clone();
        let lightning_fast_id =
            ContentId::new("ww.school_feature.charms.lightning-fast-wand").unwrap();
        let lightning_fast = ruleset_catalog
            .options
            .iter()
            .find(|option| option.id == lightning_fast_id)
            .expect("Charms should offer Lightning-Fast Wand")
            .clone();
        let mut state = app.engine.state().clone();
        super::apply_option(
            state.character.as_mut().unwrap(),
            &lightning_fast,
            &ruleset_catalog,
        )
        .expect("the Charms feature should apply to this level-18 character");
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should define a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.constitution").unwrap(), 0);
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 5,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(18));

        let expulso = ContentId::new("ww.spell.expulso").unwrap();
        let stupefy = ContentId::new("ww.spell.stupefy").unwrap();
        let quickened = ContentId::new("ww.metamagic.quickened-spell").unwrap();
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        let character = state.character.as_mut().unwrap();
        character
            .spellcasting
            .known_spells
            .extend([expulso.clone(), stupefy.clone()]);
        character.resources.insert(
            sorcery_points,
            CharacterResource {
                current: 2,
                maximum: 3,
            },
        );
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let replay_base = state.clone();
        let replay_event_count = state.event_log.len();
        app.engine = campaign_engine(state, campaign).unwrap();

        (
            app,
            save_dir,
            ruleset_catalog,
            expulso,
            stupefy,
            quickened,
            replay_base,
            replay_event_count,
        )
    }

    #[test]
    fn academy_lightning_fast_wand_grants_quickened_spell_and_removes_action_limit() {
        use crate::action::UiAction;

        let (
            mut app,
            save_dir,
            ruleset_catalog,
            expulso,
            stupefy,
            quickened,
            replay_base,
            replay_event_count,
        ) = lightning_fast_wand_fixture();

        assert!(
            app.learned_spellbook_metamagic()
                .iter()
                .any(|(option, _, _)| option == &quickened)
        );
        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == expulso)
            .expect("Expulso should appear in the spellbook");
        app.update(UiAction::CastSpell);
        app.spellbook_cast_metamagic_options.push(quickened);
        assert!(
            app.spellbook_cast_preview_text()
                .is_some_and(|preview| preview.contains("any action spell may follow"))
        );
        app.update(UiAction::Confirm);

        let state = app.engine.state().clone();
        let combat = state.combat.as_ref().unwrap();
        assert!(
            combat.bonus_action_used,
            "last event: {:?}; message: {:?}",
            state.event_log.last(),
            app.creation_message
        );
        assert!(!combat.bonus_spell_limits_action);
        let resolution = state.event_log.iter().find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => {
                cast.magic_events.iter().find_map(|event| match event {
                    MagicEvent::SpellCastResolved { resolution } if resolution.quickened_spell => {
                        Some(resolution)
                    }
                    _ => None,
                })
            }
            _ => None,
        });
        assert!(
            resolution
                .is_some_and(|resolution| { !resolution.quickened_spell_action_cantrip_only })
        );

        let replay_events = state.event_log[replay_event_count..].to_vec();
        let mut replayed = replay_base;
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            &replay_events,
            &InventoryRules::default(),
            &storyforge_core::LootRules::default(),
            &ruleset_catalog,
            &storyforge_core::MagicRules::default(),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);

        let follow_up = app.engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: stupefy,
            slot_level: Some(2),
            character_level: 18,
            target: CombatTarget::Enemy,
        });
        assert!(!matches!(
            follow_up.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(saved.payload.game.event_log.iter().any(|event| {
            let GameEvent::TargetedSpellCast(cast) = event else {
                return false;
            };
            cast.magic_events.iter().any(|event| {
                matches!(event, MagicEvent::SpellCastResolved { resolution }
                    if resolution.quickened_spell && !resolution.quickened_spell_action_cantrip_only)
            })
        }));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_reparifors_with_upcast_healing_and_resumes() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(3));
        let reparifors = ContentId::new("ww.spell.reparifors").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(reparifors.clone());
        spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 4,
            },
        );
        spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 2,
            },
        );
        let hp_before = state.player_character.as_ref().unwrap().hp;
        app.engine = campaign_engine(state, campaign).unwrap();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == reparifors)
            .unwrap();
        app.update(UiAction::CastSpell);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("Restore 1d8 hit points")
        );

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(2));
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert_eq!(preview.matches("Restore 1d8 hit points").count(), 2);
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert!(state.player_character.as_ref().unwrap().hp > hp_before);
        let slots = &state.character.as_ref().unwrap().spellcasting.slots;
        assert_eq!(slots[&1].current, 1);
        assert_eq!(slots[&2].current, 0);
        assert_eq!(
            state
                .event_log
                .iter()
                .filter(|event| matches!(event, GameEvent::DiceRolled { .. }))
                .count(),
            2
        );
        assert!(matches!(
            state.event_log.iter().find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast.applications.as_slice()),
                _ => None,
            }),
            Some([
                storyforge_core::SpellEffectApplication::Healing { .. },
                storyforge_core::SpellEffectApplication::ConditionCureResolved {
                    condition: None,
                    previous: None,
                    current: None,
                    ..
                },
                storyforge_core::SpellEffectApplication::Healing { .. }
            ])
        ));

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.player_character, state.player_character);
        assert_eq!(saved.payload.dice_log.len(), 2);
        assert_eq!(
            saved
                .payload
                .game
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the end-to-end test verifies rejection, TUI selection, replay, and save/resume together"
    )]
    fn academy_spellbook_selects_one_reparifors_condition_to_cure() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(1));
        let reparifors = ContentId::new("ww.spell.reparifors").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(reparifors.clone());
        spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut combat = CombatState::from_setup(DuelSetup {
            encounter_id: ContentId::new("test.encounter.reparifors-cure").unwrap(),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 20,
            enemy_ac: 25,
            enemy_attack_bonus: -20,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_held_objects: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            opponent: None,
            item_heal: 4,
        });
        combat.conditions = vec![
            storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: ContentId::new("ww.condition.melofors").unwrap(),
                source_spell: Some(ContentId::new("ww.spell.melofors").unwrap()),
                source_spell_level: Some(3),
                rounds_remaining: 5,
                ends_on_save: Some(ContentId::new("core.ability.wisdom").unwrap()),
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: Some(13),
                pending_damage: None,
                sustained_cast: None,
            },
            storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: ContentId::new("ww.condition.petrificus-paralyzed").unwrap(),
                source_spell: None,
                source_spell_level: None,
                rounds_remaining: 5,
                ends_on_save: None,
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            },
        ];
        state.combat = Some(combat);
        let ruleset_catalog = campaign.ruleset.catalog.clone();
        app.engine = campaign_engine(state, campaign).unwrap();

        let before = app.engine.state().clone();
        let invalid = app
            .engine
            .dispatch(GameCommand::CastSpellAtTargetWithAdjustments {
                spell: reparifors.clone(),
                slot_level: Some(1),
                free_cast_resource: None,
                character_level: 3,
                target: CombatTarget::Player,
                held_object_target: None,
                object_drop_direction: None,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
                condition_to_remove: Some(ContentId::new("ww.condition.unconscious").unwrap()),
            });
        assert!(matches!(
            invalid.as_slice(),
            [GameEvent::CommandRejected { reason }]
                if reason.contains("not available to this spell")
        ));
        assert_eq!(app.engine.state().character, before.character);
        assert_eq!(app.engine.state().combat, before.combat);
        assert_eq!(app.engine.state().rng_counter, before.rng_counter);

        let overlevel = app
            .engine
            .dispatch(GameCommand::CastSpellAtTargetWithAdjustments {
                spell: reparifors.clone(),
                slot_level: Some(1),
                free_cast_resource: None,
                character_level: 3,
                target: CombatTarget::Player,
                held_object_target: None,
                object_drop_direction: None,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
                condition_to_remove: Some(ContentId::new("ww.condition.melofors").unwrap()),
            });
        assert!(matches!(
            overlevel.as_slice(),
            [GameEvent::CommandRejected { reason }]
                if reason.contains("source spell level exceeds this cure's level")
        ));
        assert_eq!(app.engine.state().character, before.character);
        assert_eq!(app.engine.state().combat, before.combat);
        assert_eq!(app.engine.state().rng_counter, before.rng_counter);

        let healing_without_cure = app.engine.dispatch(GameCommand::CastSpellAtTarget {
            spell: reparifors.clone(),
            slot_level: Some(1),
            character_level: 3,
            target: CombatTarget::Player,
        });
        assert!(healing_without_cure.iter().any(|event| matches!(
            event,
            GameEvent::TargetedSpellCast(cast)
                if cast.condition_to_remove.is_none()
                    && cast.applications.iter().any(|application| matches!(
                        application,
                        storyforge_core::SpellEffectApplication::Healing { .. }
                    ))
        )));
        assert!(
            app.engine
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .iter()
                .any(|active| active.condition.as_str() == "ww.condition.melofors")
        );

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == reparifors)
            .unwrap();
        app.update(UiAction::CastSpell);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        assert!(
            app.spellbook_condition_cure_summary()
                .unwrap()
                .contains("No condition selected")
        );
        app.update(UiAction::CycleConditionCureNext);
        assert!(
            app.spellbook_condition_cure_summary()
                .unwrap()
                .contains("Pumpkin Head (Melofors)")
        );
        let replay_base = app.engine.state().clone();
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let conditions = &state.combat.as_ref().unwrap().conditions;
        assert!(conditions.iter().any(|active| {
            active.target == CombatTarget::Player
                && active.condition.as_str() == "ww.condition.petrificus-paralyzed"
        }));
        assert!(!conditions.iter().any(|active| {
            active.target == CombatTarget::Player
                && active.condition.as_str() == "ww.condition.melofors"
        }));
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&3].current,
            0
        );
        let cast = state
            .event_log
            .iter()
            .filter_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .next_back()
            .unwrap();
        assert_eq!(
            cast.condition_to_remove.as_ref().unwrap().as_str(),
            "ww.condition.melofors"
        );
        assert!(cast.applications.iter().any(|application| matches!(
            application,
            storyforge_core::SpellEffectApplication::ConditionCureResolved {
                condition: Some(condition),
                ..
            } if condition.as_str() == "ww.condition.melofors"
        )));
        let new_events = state.event_log[replay_base.event_log.len()..].to_vec();
        let mut replayed = replay_base;
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            &new_events,
            &InventoryRules::default(),
            &storyforge_core::LootRules::default(),
            &ruleset_catalog,
            &storyforge_core::MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);
        assert_eq!(replayed.rng_counter, state.rng_counter);

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert_eq!(saved.payload.game.character, state.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the spellbook test covers dispel choices, ruleset exclusions, replay, and save/resume"
    )]
    fn academy_spellbook_selects_a_finite_incantatem_effect() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(3));
        let finite = ContentId::new("ww.spell.finite-incantatem").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(finite.clone());
        spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut combat = CombatState::from_setup(DuelSetup {
            encounter_id: ContentId::new("test.encounter.finite-incantatem").unwrap(),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 20,
            enemy_ac: 25,
            enemy_attack_bonus: -20,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_held_objects: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            opponent: None,
            item_heal: 4,
        });
        combat.conditions = vec![
            storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: ContentId::new("ww.condition.furnunculus").unwrap(),
                source_spell: Some(ContentId::new("ww.spell.furnunculus").unwrap()),
                source_spell_level: Some(0),
                rounds_remaining: 5,
                ends_on_save: None,
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            },
            storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: ContentId::new("ww.condition.melofors").unwrap(),
                source_spell: Some(ContentId::new("ww.spell.melofors").unwrap()),
                source_spell_level: Some(3),
                rounds_remaining: 5,
                ends_on_save: None,
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            },
            storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: ContentId::new("ww.condition.rictusempra").unwrap(),
                source_spell: Some(ContentId::new("ww.spell.rictusempra").unwrap()),
                source_spell_level: Some(1),
                rounds_remaining: 5,
                ends_on_save: None,
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            },
        ];
        state.combat = Some(combat);
        let ruleset_catalog = campaign.ruleset.catalog.clone();
        app.engine = campaign_engine(state, campaign).unwrap();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == finite)
            .unwrap();
        app.update(UiAction::CastSpell);
        assert!(
            app.spellbook_condition_cure_summary()
                .unwrap()
                .contains("No spell effect selected")
        );
        app.update(UiAction::CycleConditionCureNext);
        assert!(
            app.spellbook_condition_cure_summary()
                .unwrap()
                .contains("Furnunculus")
        );
        let replay_base = app.engine.state().clone();
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let conditions = &state.combat.as_ref().unwrap().conditions;
        assert!(
            !conditions
                .iter()
                .any(|active| { active.condition.as_str() == "ww.condition.furnunculus" })
        );
        assert!(
            conditions
                .iter()
                .any(|active| { active.condition.as_str() == "ww.condition.melofors" })
        );
        assert!(
            conditions
                .iter()
                .any(|active| { active.condition.as_str() == "ww.condition.rictusempra" })
        );
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&2].current,
            0
        );
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .unwrap();
        assert_eq!(
            cast.condition_to_remove.as_ref().unwrap().as_str(),
            "ww.condition.furnunculus"
        );
        assert!(cast.applications.iter().any(|application| matches!(
            application,
            storyforge_core::SpellEffectApplication::DispelResolved {
                source_spell: Some(source_spell),
                source_spell_level: Some(0),
                dispelled: true,
                ..
            } if source_spell.as_str() == "ww.spell.furnunculus"
        )));
        let new_events = state.event_log[replay_base.event_log.len()..].to_vec();
        let mut replayed = replay_base;
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            &new_events,
            &InventoryRules::default(),
            &storyforge_core::LootRules::default(),
            &ruleset_catalog,
            &storyforge_core::MagicRules::new(9, SpellPreparation::KnownSpells).unwrap(),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);
        assert_eq!(replayed.rng_counter, state.rng_counter);

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert_eq!(saved.payload.game.character, state.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_brackium_emendo_with_slot_scaling_and_resumes() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let player = crate::headless_character(3);
        state.player_character = Some(player);
        state.player_character.as_mut().unwrap().hp = 1;
        let brackium = ContentId::new("ww.spell.brackium-emendo").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(brackium.clone());
        for slot in [4, 5] {
            spellcasting.slots.insert(
                slot,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        app.engine = campaign_engine(state, campaign).unwrap();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == brackium)
            .unwrap();
        app.update(UiAction::CastSpell);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("Restore 5d10 + casting ability modifier hit points")
        );

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(5));
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("Restore 6d10 + casting ability modifier hit points")
        );
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert!(state.player_character.as_ref().unwrap().hp > 1);
        let slots = &state.character.as_ref().unwrap().spellcasting.slots;
        assert_eq!(slots[&4].current, 1);
        assert_eq!(slots[&5].current, 0);

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.player_character, state.player_character);
        assert_eq!(saved.payload.dice_log.len(), 1);
        assert_eq!(
            saved.payload.dice_log[0].request.dice,
            [DiceGroup {
                count: 6,
                sides: 10
            }]
        );
        assert_eq!(
            saved
                .payload
                .game
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&5]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test verifies Ferula preview, healing, outside-duel application, and save state"
    )]
    #[test]
    fn academy_spellbook_casts_ferula_only_below_half_hp_and_resumes() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(1));
        state
            .character
            .as_mut()
            .unwrap()
            .abilities
            .insert(ContentId::new("core.ability.intelligence").unwrap(), 16);
        let ferula = ContentId::new("ww.spell.ferula").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(ferula.clone());
        spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 4,
            },
        );
        app.engine = campaign_engine(state, campaign).unwrap();

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == ferula)
            .unwrap();
        app.update(UiAction::CastSpell);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        assert_eq!(
            app.spellbook_cast_preview_text().as_deref(),
            Some(
                "Restore twice the casting ability modifier hit points; target must have at most 50% of max HP\nApply Ferula Bandaging for 100 rounds"
            )
        );
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert_eq!(
            state.player_character.as_ref().unwrap().hp,
            7,
            "Ferula cast events: {:?}",
            state.event_log
        );
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&1].current,
            0
        );
        let ferula_applications = state.event_log.iter().find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(&cast.applications),
            _ => None,
        });
        assert!(matches!(
            ferula_applications.map(Vec::as_slice),
            Some([
                storyforge_core::SpellEffectApplication::Healing { .. },
                storyforge_core::SpellEffectApplication::ConditionNotTrackedOutsideDuel {
                    target: CombatTarget::Player,
                    condition,
                }
            ]) if condition.as_str() == "ww.condition.ferula-bandaged"
        ));
        let roll = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => {
                    cast.applications.first().and_then(|application| {
                        if let storyforge_core::SpellEffectApplication::Healing { roll, .. } =
                            application
                        {
                            Some(roll)
                        } else {
                            None
                        }
                    })
                }
                _ => None,
            })
            .expect("Ferula should record a replayable modifier roll");
        assert!(roll.request.dice.is_empty());
        assert_eq!(roll.request.modifier, 6);
        assert_eq!(roll.total, 6);

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.player_character, state.player_character);
        assert_eq!(saved.payload.dice_log.len(), 1);
        assert_eq!(saved.payload.dice_log[0].request.dice, Vec::new());
        assert_eq!(
            saved
                .payload
                .game
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn spellbook_requires_a_valid_opponent_for_stupefy_and_keeps_its_target_locked() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(2, "ww.casting.intellect", None);
        let mut campaign = app.campaign.take().unwrap();
        let stupefy = ContentId::new("ww.spell.stupefy").unwrap();
        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == stupefy)
            .expect("W&W should define Stupefy");
        spell.level = 1;
        let mut state = app.engine.state().clone();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(stupefy.clone());
        state.character.as_mut().unwrap().spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == stupefy)
            .expect("Stupefy should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(!app.spellbook_casting());
        assert!(
            app.creation_message
                .as_deref()
                .unwrap()
                .contains("within 60 feet")
        );

        let mut setup = app
            .campaign
            .as_ref()
            .unwrap()
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 61,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        let mut state = app.engine.state().clone();
        state.combat = Some(CombatState::from_setup(setup.clone()));
        app.engine = campaign_engine(state, app.campaign.as_ref().unwrap())
            .expect("campaign rules should build");
        app.update(UiAction::CastSpell);
        assert!(!app.spellbook_casting());
        assert!(
            app.creation_message
                .as_deref()
                .unwrap()
                .contains("within 60 feet")
        );

        setup.opponent.as_mut().unwrap().distance_feet = 30;
        let mut state = app.engine.state().clone();
        state.combat = Some(CombatState::from_setup(setup));
        app.engine = campaign_engine(state, app.campaign.as_ref().unwrap())
            .expect("campaign rules should build");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        assert!(!app.spellbook_can_cycle_cast_target());
        app.update(UiAction::MoveLeft);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("ranged spell attack")
        );

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn spellbook_allows_stupefy_against_a_beast_from_slot_four() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(2, "ww.casting.intellect", None);
        let campaign = app.campaign.take().unwrap();
        let stupefy = ContentId::new("ww.spell.stupefy").unwrap();
        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        character.spellcasting.known_spells.push(stupefy.clone());
        for slot_level in [2, 4] {
            character.spellcasting.slots.insert(
                slot_level,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Beast,
            distance_feet: 30,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == stupefy)
            .expect("Stupefy should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_slot, Some(2));
        app.update(UiAction::Confirm);
        assert!(app.spellbook_casting());
        assert!(
            app.creation_message
                .as_deref()
                .unwrap()
                .contains("slot level 4 or higher")
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            1
        );

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(4));
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("against beasts: 100 rounds")
        );
        app.update(UiAction::Confirm);
        assert!(!app.spellbook_casting());
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&4]
                .current,
            0
        );

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn spellbook_offers_beast_targeting_for_a_caretaker_healing_spell() {
        use crate::action::UiAction;

        let (mut app, save_dir) =
            level_up_fixture_for_class(1, "ww.casting.willpower", Some("ww.school.magizoology"));
        let campaign = app.campaign.take().unwrap();
        let caretaker = ContentId::new("ww.feature.school.magizoology.caretaker").unwrap();
        let rennervate = ContentId::new("ww.spell.rennervate").unwrap();
        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        character.features.insert(caretaker);
        character.spellcasting.known_spells.push(rennervate.clone());
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Beast,
            distance_feet: 10,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        let mut combat = CombatState::from_setup(setup);
        combat.conditions.push(storyforge_core::CombatCondition {
            target: CombatTarget::Enemy,
            condition: ContentId::new("ww.condition.unconscious").unwrap(),
            source_spell: None,
            source_spell_level: None,
            rounds_remaining: 5,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.combat = Some(combat);
        state.player_character = Some(crate::headless_character(1_000));
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == rennervate)
            .expect("Rennervate should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        assert!(app.spellbook_can_cycle_cast_target());
        app.update(UiAction::CycleSelectionMode);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
        app.update(UiAction::CycleSelectionMode);
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        app.update(UiAction::Confirm);
        assert!(!app.spellbook_casting());
        assert!(
            !app.engine
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .iter()
                .any(|condition| condition.condition.as_str() == "ww.condition.unconscious")
        );

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks beast targeting, slot rejection, and slot-three casting in the UI"
    )]
    #[test]
    fn spellbook_keeps_petrificus_aimed_at_a_beast_until_slot_three() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(2, "ww.casting.intellect", None);
        let mut campaign = app.campaign.take().unwrap();
        let petrificus = ContentId::new("ww.spell.petrificus-totalus").unwrap();
        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == petrificus)
            .expect("W&W should define Petrificus Totalus");
        spell.level = 1;

        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        character.spellcasting.known_spells.push(petrificus.clone());
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Beast,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == petrificus)
            .expect("Petrificus Totalus should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        assert!(!app.spellbook_can_cycle_cast_target());
        assert_eq!(app.spellbook_cast_slot, Some(1));
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("petrificus-prone"));
        assert!(preview.contains("petrificus-paralyzed"));
        app.update(UiAction::Confirm);
        assert!(app.spellbook_casting());
        assert!(
            app.creation_message
                .as_deref()
                .unwrap()
                .contains("slot level 3 or higher")
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(3));
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("petrificus-prone"));
        assert!(preview.contains("petrificus-paralyzed"));
        app.update(UiAction::Confirm);
        assert!(!app.spellbook_casting());
        assert!(
            !app.engine
                .state()
                .combat
                .as_ref()
                .unwrap()
                .conditions
                .is_empty()
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&3]
                .current,
            0
        );

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_bombarda_as_a_targeted_cantrip() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let bombarda = ContentId::new("ww.spell.bombarda").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(bombarda.clone());
        state.character.as_mut().unwrap().spellcasting.slots.clear();
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == bombarda)
            .expect("Bombarda should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("ranged spell attack"));
        assert!(preview.contains("1d10"));
        assert!(preview.contains("ww.damage.bludgeoning"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert!(matches!(
            cast.magic_events.as_slice(),
            [storyforge_core::MagicEvent::SpellCastResolved { resolution }]
                if resolution.slot_level.is_none()
                    && matches!(resolution.effects.as_slice(),
                        [storyforge_core::SpellEffect::RangedSpellAttack { on_hit, .. }]
                            if on_hit.len() == 1)
        ));
        assert!(
            state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .is_empty()
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(saved.payload.dice_log.len() >= 2);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test verifies the spellbook cast, damage adjustment, and counterspell removal"
    )]
    #[test]
    fn academy_spellbook_previews_and_casts_diffindo_with_save_for_half() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup
            .enemy_damage_resistances
            .push(ContentId::new("ww.damage.slashing").unwrap());
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 30,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Medium),
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.dexterity").unwrap(), 127);
        state.combat = Some(CombatState::from_setup(setup));
        state
            .combat
            .as_mut()
            .unwrap()
            .conditions
            .push(storyforge_core::CombatCondition {
                target: CombatTarget::Enemy,
                condition: ContentId::new("ww.condition.incarcerous").unwrap(),
                source_spell: None,
                source_spell_level: None,
                rounds_remaining: 10,
                ends_on_save: None,
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            });
        state.player_character = Some(crate::headless_character(1));
        let diffindo = ContentId::new("ww.spell.diffindo").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(diffindo.clone());
        state.character.as_mut().unwrap().spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == diffindo)
            .expect("Diffindo should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("dexterity save against spell save DC"));
        assert!(preview.contains("4d4 ww.damage.slashing"));
        assert!(preview.contains("Half of 4d4 ww.damage.slashing damage"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert!(matches!(
            cast.applications.as_slice(),
            [
                storyforge_core::SpellEffectApplication::SavingThrow {
                    success: true,
                    effects,
                    ..
                },
                storyforge_core::SpellEffectApplication::ConditionsChanged {
                    condition,
                    previous,
                    current,
                    ..
                },
            ] if matches!(effects.as_slice(),
                [storyforge_core::SpellEffectApplication::Damage {
                    half_damage: true,
                    damage_resisted: true,
                    ..
                }])
                && condition.as_str() == "ww.condition.incarcerous"
                && previous.iter().any(|active| active.condition == *condition)
                && current.iter().all(|active| active.condition != *condition)
        ));
        assert_eq!(
            app.creation_message.as_deref(),
            Some("Spell cast resolved; the target's resistance halved damage.")
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(
            saved
                .payload
                .dice_log
                .iter()
                .any(|entry| { entry.request.label == "Diffindo: Dexterity save" })
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_incarcerous_and_resumes_restrained_target() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(3, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should define a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.strength").unwrap(), -20);
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 5,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Medium),
            on_ground: Some(true),
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(3));
        let incarcerous = ContentId::new("ww.spell.incarcerous").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(incarcerous.clone());
        state.character.as_mut().unwrap().spellcasting.slots.insert(
            2,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == incarcerous)
            .expect("Incarcerous should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("strength save against spell save DC"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let active = state
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .find(|active| active.condition.as_str() == "ww.condition.incarcerous")
            .expect("a failed Strength save should restrain the target");
        assert_eq!(active.target, CombatTarget::Enemy);
        assert_eq!(active.source_spell, Some(incarcerous));
        assert_eq!(active.source_spell_level, Some(2));
        assert_eq!(active.rounds_remaining, 14_399);
        assert!(state.event_log.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll }
                if roll.request.label == "Rain Wraith attack"
                    && roll.request.mode == storyforge_core::RollMode::Disadvantage
        )));

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test verifies slot-specific preview, safe rejection, and a successful saved cast"
    )]
    #[test]
    fn academy_spellbook_previews_diffindo_size_by_slot_and_rejects_early() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 30,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Large),
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.dexterity").unwrap(), 127);
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let diffindo = ContentId::new("ww.spell.diffindo").unwrap();
        let character = state.character.as_mut().unwrap();
        character.spellcasting.known_spells.push(diffindo.clone());
        for level in [1, 2] {
            character.spellcasting.slots.insert(
                level,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == diffindo)
            .expect("Diffindo should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        let first_level_preview = app.spellbook_cast_preview_text().unwrap();
        assert!(first_level_preview.contains("up to Medium within 30 feet"));
        app.update(UiAction::Confirm);
        assert!(app.spellbook_casting());
        assert!(
            app.creation_message
                .as_deref()
                .is_some_and(|message| message.contains("maximum target size (Medium)"))
        );
        let rejected_state = app.engine.state();
        assert_eq!(rejected_state.rng_counter, 0);
        assert_eq!(
            rejected_state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        assert_eq!(
            rejected_state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            1
        );

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(2));
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("up to Large within 30 feet")
        );
        app.update(UiAction::Confirm);
        assert!(!app.spellbook_casting());
        assert!(
            app.engine
                .state()
                .event_log
                .iter()
                .any(|event| matches!(event, GameEvent::TargetedSpellCast(_)))
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&1]
                .current,
            1
        );
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            0
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, app.engine.state().combat);
        assert_eq!(saved.payload.game.character, app.engine.state().character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_offers_anapneo_only_for_a_downed_opponent() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.take().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 30,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Medium),
            on_ground: Some(true),
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let anapneo = ContentId::new("ww.spell.anapneo").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(anapneo.clone());
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == anapneo)
            .expect("Anapneo should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(!app.spellbook_casting());
        assert!(
            app.creation_message
                .as_deref()
                .is_some_and(|message| { message.contains("downed living opponent within range") })
        );

        let mut downed_state = app.engine.state().clone();
        let combat = downed_state.combat.as_mut().unwrap();
        combat.enemy_hp = 0;
        combat.set_life_state(
            CombatTarget::Enemy,
            storyforge_core::CombatLifeState::Downed,
        );
        let campaign = app.campaign.take().unwrap();
        app.engine = campaign_engine(downed_state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        assert!(!app.spellbook_can_cycle_cast_target());
        app.update(UiAction::Confirm);

        assert!(!app.spellbook_casting());
        assert!(app.engine.state().event_log.iter().any(|event| matches!(
            event,
            GameEvent::TargetedSpellCast(cast)
                if matches!(cast.applications.as_slice(), [storyforge_core::SpellEffectApplication::Stabilized {
                    target: CombatTarget::Enemy
                }])
        )));
        assert!(app.engine.state().event_log.iter().any(|event| matches!(
            event,
            GameEvent::CombatEnded {
                outcome: storyforge_core::CombatOutcome::Victory,
                ..
            }
        )));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_menu_offers_medicine_for_a_ferula_bandaged_downed_opponent() {
        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.take().unwrap();
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(1));
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 30,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Medium),
            on_ground: Some(true),
            wearing_shoes: None,
        });
        let mut combat = CombatState::from_setup(setup);
        combat.enemy_hp = 0;
        combat.set_life_state(
            CombatTarget::Enemy,
            storyforge_core::CombatLifeState::Downed,
        );
        combat.conditions.push(storyforge_core::CombatCondition {
            target: CombatTarget::Enemy,
            condition: ContentId::new("ww.condition.ferula-bandaged").unwrap(),
            source_spell: Some(ContentId::new("ww.spell.ferula").unwrap()),
            source_spell_level: Some(0),
            rounds_remaining: 100,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.combat = Some(combat);
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        assert_eq!(
            app.combat_actions(),
            vec![storyforge_core::CombatAction::AttemptStabilization]
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the spellbook test covers the save outcome, spent slot, and save persistence together"
    )]
    #[test]
    fn academy_spellbook_previews_and_casts_flipendo_with_save_for_half() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.strength").unwrap(), 127);
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        state
            .character
            .as_mut()
            .unwrap()
            .abilities
            .insert(ContentId::new("core.ability.intelligence").unwrap(), 16);
        let flipendo = ContentId::new("ww.spell.flipendo").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(flipendo.clone());
        state.character.as_mut().unwrap().spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == flipendo)
            .expect("Flipendo should appear in the spellbook");
        let spell_entry = app
            .spellbook_entries()
            .into_iter()
            .find(|spell| spell.id == flipendo)
            .expect("Flipendo should appear in the spellbook");
        assert!(spell_entry.description.contains("success pushes it 5 feet"));
        assert!(
            spell_entry
                .description
                .contains("A failed save also knocks the target prone")
        );
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("strength save against spell save DC"));
        assert!(preview.contains("1d10 ww.damage.bludgeoning"));
        assert!(preview.contains("Half of 1d10 ww.damage.bludgeoning damage"));
        assert!(preview.contains("5 ft × spellcasting modifier"));
        assert!(preview.contains("5 ft + 0 ft × spellcasting modifier"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert!(
            matches!(
                cast.applications.as_slice(),
                [storyforge_core::SpellEffectApplication::SavingThrow {
                    success: true,
                    effects,
                    ..
                }] if matches!(effects.as_slice(),
                    [
                        storyforge_core::SpellEffectApplication::Damage { half_damage: true, .. },
                        storyforge_core::SpellEffectApplication::KnockbackResolved {
                            pushed_feet: 5,
                            previous_distance_feet: 60,
                            current_distance_feet: 65,
                            ..
                        }
                    ])
            ),
            "unexpected Flipendo effects: {:#?}",
            cast.applications
        );
        assert!(!app.engine.duel_combatant_is_prone(CombatTarget::Enemy));
        assert!(state.combat.as_ref().unwrap().enemy_hp < 1_000);
        assert_eq!(
            state
                .combat
                .as_ref()
                .unwrap()
                .setup
                .opponent
                .as_ref()
                .unwrap()
                .distance_feet,
            35
        );
        assert_eq!(
            state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .get(&1)
                .unwrap()
                .current,
            0
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(
            saved
                .payload
                .dice_log
                .iter()
                .any(|entry| entry.request.label == "Flipendo: Strength save")
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the duel regression checks Flipendo damage, knockback, Prone, and saved state together"
    )]
    #[test]
    fn academy_spellbook_flipendo_failure_pushes_by_spellcasting_modifier() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 0,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.strength").unwrap(), -128);
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        state
            .character
            .as_mut()
            .unwrap()
            .abilities
            .insert(ContentId::new("core.ability.intelligence").unwrap(), 16);
        let flipendo = ContentId::new("ww.spell.flipendo").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(flipendo.clone());
        state.character.as_mut().unwrap().spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == flipendo)
            .expect("Flipendo should appear in the spellbook");
        app.update(UiAction::CastSpell);
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert!(
            matches!(
                cast.applications.as_slice(),
                [storyforge_core::SpellEffectApplication::SavingThrow {
                    success: false,
                    effects,
                    ..
                }] if matches!(effects.as_slice(),
                    [
                        storyforge_core::SpellEffectApplication::Damage { half_damage: false, .. },
                        storyforge_core::SpellEffectApplication::KnockbackResolved {
                            pushed_feet: 15,
                            previous_distance_feet: 0,
                            current_distance_feet: 15,
                            ..
                        },
                        storyforge_core::SpellEffectApplication::ConditionsChanged {
                            condition,
                            ..
                        }
                    ] if condition.as_str() == "ww.condition.petrificus-prone")
            ),
            "unexpected Flipendo failure effects: {:#?}",
            cast.applications
        );
        assert!(app.engine.duel_combatant_is_prone(CombatTarget::Enemy));
        assert_eq!(
            state
                .combat
                .as_ref()
                .unwrap()
                .setup
                .opponent
                .as_ref()
                .unwrap()
                .distance_feet,
            15
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test covers Depulso preview, push distance, upcasting, and resume"
    )]
    #[test]
    fn academy_spellbook_casts_depulso_with_modifier_and_slot_upcast_distance() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 30,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Medium),
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_ability_check_modifiers
            .insert(ContentId::new("core.ability.strength").unwrap(), -128);
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(30));
        let depulso = ContentId::new("ww.spell.depulso").unwrap();
        let character = state.character.as_mut().unwrap();
        character.classes[0].level = 9;
        character
            .abilities
            .insert(ContentId::new("core.ability.intelligence").unwrap(), 16);
        character.spellcasting.known_spells.push(depulso.clone());
        character.spellcasting.slots.insert(
            5,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == depulso)
            .expect("Depulso should appear in the spellbook");
        let spell_entry = app
            .spellbook_entries()
            .into_iter()
            .find(|spell| spell.id == depulso)
            .expect("Depulso should appear in the spellbook");
        assert!(
            spell_entry
                .description
                .contains("object it wears or carries")
        );
        app.update(UiAction::CastSpell);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("add 10 ft per spell level above base"));
        assert!(preview.contains("Strength +8 contested"));
        assert!(preview.contains("Advantage if the target is Medium or smaller"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        let [
            storyforge_core::SpellEffectApplication::ContestedKnockbackResolved {
                caster_check,
                target_check,
                success: true,
                pushed_feet: 40,
                previous_distance_feet: 30,
                current_distance_feet: 70,
                ..
            },
        ] = cast.applications.as_slice()
        else {
            panic!("Depulso should resolve the creature Strength contest");
        };
        assert_eq!(
            caster_check.request.mode,
            storyforge_core::RollMode::Advantage
        );
        assert_eq!(caster_check.request.modifier, 8);
        assert_eq!(target_check.request.modifier, -128);
        assert_eq!(
            state
                .combat
                .as_ref()
                .unwrap()
                .setup
                .opponent
                .as_ref()
                .unwrap()
                .distance_feet,
            40
        );
        assert_eq!(
            state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .get(&5)
                .unwrap()
                .current,
            0
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn depulso_spellbook_defaults_to_creature_and_can_select_a_carried_object() {
        use crate::action::UiAction;

        let (mut app, spell_id, object_ids, save_dir) = spellbook_expelliarmus_fixture();
        let mut campaign = app.campaign.take().expect("campaign should be loaded");
        let spell = campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("fixture spell should exist");
        spell.title = "Depulso".to_owned();
        spell.level = 3;
        spell.casting.targets = storyforge_core::SpellTargets::VisibleCreatureWithin { feet: 60 };
        spell.effects = vec![SpellEffect::Knockback {
            base_feet: 5,
            casting_modifier_multiplier: 5,
            feet_per_spell_level_above_base: 10,
            allow_held_object_target: true,
            contest_strength_modifier: Some(8),
        }];
        let mut state = app.engine.state().clone();
        state.player_character = Some(crate::headless_character(30));
        state
            .combat
            .as_mut()
            .expect("fixture duel should be active")
            .setup
            .enemy_ability_check_modifiers
            .insert(
                ContentId::new("core.ability.strength").expect("ability ID is valid"),
                -128,
            );
        app.engine = campaign_engine(state, &campaign).expect("campaign rules should build");
        app.campaign = Some(campaign);

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == spell_id)
            .expect("Depulso should appear in the spellbook");
        app.update(UiAction::CastSpell);

        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_held_object, None);
        assert!(
            app.spellbook_condition_cure_summary()
                .is_some_and(|summary| summary.contains("creature (default)"))
        );
        app.update(UiAction::CycleConditionCureNext);
        assert_eq!(
            app.spellbook_cast_held_object.as_ref(),
            Some(&object_ids[0])
        );
        assert!(
            app.spellbook_condition_cure_summary()
                .is_some_and(|summary| summary.contains("Opponent's wand"))
        );
        app.update(UiAction::Confirm);

        assert!(
            !app.spellbook_casting(),
            "Depulso cast was rejected: {:?}",
            app.creation_message
        );
        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the Depulso cast");
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::HeldObjectKnockbackResolved {
                object,
                success: true,
                ..
            }] if object.id == object_ids[0]
        ));
        assert_eq!(state.combat.as_ref().unwrap().enemy_held_objects.len(), 1);
        assert_eq!(state.combat.as_ref().unwrap().dropped_objects.len(), 1);
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the spellbook integration test checks preview, command result, replay, and saved cast state as one flow"
    )]
    fn academy_spellbook_previews_and_casts_deprimo_with_combined_upcast_damage() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 120,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.strength").unwrap(), 127);
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(30));
        let deprimo = ContentId::new("ww.spell.deprimo").unwrap();
        let character = state.character.as_mut().unwrap();
        character.classes[0].level = 7;
        character.spellcasting.known_spells.push(deprimo.clone());
        character.spellcasting.slots.insert(
            4,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == deprimo)
            .expect("Deprimo should appear in the spellbook");
        let spell_entry = app
            .spellbook_entries()
            .into_iter()
            .find(|spell| spell.id == deprimo)
            .expect("Deprimo should appear in the spellbook");
        assert!(
            spell_entry
                .description
                .contains("Ritual casting and flat-surface collapse are not modeled")
        );
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("strength save against spell save DC"));
        assert!(preview.contains("6d8 ww.damage.bludgeoning"));
        assert!(preview.contains("Half of 6d8 ww.damage.bludgeoning damage"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::SavingThrow {
                success: true,
                effects,
                ..
            }] if matches!(effects.as_slice(),
                [storyforge_core::SpellEffectApplication::Damage { half_damage: true, .. }])
        ));
        assert!(state.combat.as_ref().unwrap().enemy_hp < 1_000);
        assert_eq!(
            state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .get(&4)
                .unwrap()
                .current,
            0
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the integration test checks area previews, two-target resolution, replay, and save/resume"
    )]
    #[test]
    fn academy_spellbook_previews_and_casts_confringo_with_upcast_half_damage() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let ruleset_catalog = campaign.ruleset.catalog.clone();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 10,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.dexterity").unwrap(), 127);
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(30));
        let confringo = ContentId::new("ww.spell.confringo").unwrap();
        let character = state.character.as_mut().unwrap();
        character.classes[0].level = 7;
        character.spellcasting.known_spells.push(confringo.clone());
        character.spellcasting.slots.insert(
            4,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let replay_base = state.clone();
        let replay_event_count = state.event_log.len();
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        let invalid_center_before = app.engine.state().clone();
        let invalid_center = app.engine.dispatch(GameCommand::CastSpellAtAreaPoint {
            spell: confringo.clone(),
            slot_level: Some(4),
            free_cast_resource: None,
            character_level: 7,
            target: CombatTarget::Enemy,
            center_feet_from_player: 0,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
        });
        assert!(matches!(
            invalid_center.as_slice(),
            [GameEvent::CommandRejected { .. }]
        ));
        assert_eq!(
            app.engine.state().character,
            invalid_center_before.character
        );
        assert_eq!(app.engine.state().combat, invalid_center_before.combat);
        assert_eq!(
            app.engine.state().rng_counter,
            invalid_center_before.rng_counter
        );

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == confringo)
            .expect("Confringo should appear in the spellbook");
        let spell_entry = app
            .spellbook_entries()
            .into_iter()
            .find(|spell| spell.id == confringo)
            .expect("Confringo should appear in the spellbook");
        assert!(spell_entry.description.contains("10-foot-radius sphere"));
        assert!(spell_entry.description.contains("other creatures"));
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        assert!(app.spellbook_can_cycle_area_center());
        app.update(UiAction::CycleAreaCenter);
        assert_eq!(app.spellbook_cast_area_center_feet_from_player, Some(5));
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("15-ft radius"));
        assert!(preview.contains("one shared damage roll"));
        assert!(preview.contains("dexterity save against spell save DC"));
        assert!(preview.contains("9d6 ww.damage.fire"));
        assert!(preview.contains("Half of 9d6 ww.damage.fire damage"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert_eq!(cast.area_center_feet_from_player, Some(5));
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::Area {
                radius_feet: 15,
                center_feet_from_player: Some(5),
                targets,
                ..
            }] if targets.len() == 2
                && targets.iter().any(|target| target.target == CombatTarget::Enemy)
                && targets.iter().any(|target| target.target == CombatTarget::Player)
                && targets.iter().all(|target| matches!(target.effects.as_slice(),
                    [storyforge_core::SpellEffectApplication::SavingThrow {
                        effects,
                        ..
                    }] if matches!(effects.as_slice(),
                        [storyforge_core::SpellEffectApplication::Damage { .. }])))
        ));
        let storyforge_core::SpellEffectApplication::Area { targets, .. } = &cast.applications[0]
        else {
            unreachable!("the area spell should produce an area application")
        };
        let damage_rolls = targets
            .iter()
            .map(|target| {
                let [storyforge_core::SpellEffectApplication::SavingThrow { effects, .. }] =
                    target.effects.as_slice()
                else {
                    unreachable!("each area target should make one save")
                };
                let [storyforge_core::SpellEffectApplication::Damage { roll, .. }] =
                    effects.as_slice()
                else {
                    unreachable!("each area save should resolve one damage effect")
                };
                roll
            })
            .collect::<Vec<_>>();
        assert_eq!(damage_rolls[0], damage_rolls[1]);
        assert_eq!(
            damage_rolls[0].request.dice,
            [storyforge_core::DiceGroup { count: 9, sides: 6 }]
        );
        let replay_events = state.event_log[replay_event_count..].to_vec();
        let mut replayed = replay_base;
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            &replay_events,
            &InventoryRules::default(),
            &storyforge_core::LootRules::default(),
            &ruleset_catalog,
            &storyforge_core::MagicRules::new(9, SpellPreparation::KnownSpells)
                .expect("W&W magic rules should build"),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);
        assert_eq!(replayed.rng_counter, state.rng_counter);
        assert!(state.combat.as_ref().unwrap().enemy_hp < 1_000);
        assert_eq!(
            state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .get(&4)
                .unwrap()
                .current,
            0
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the test checks Expulso preview, target-specific push, upcasting, replay, and save/resume"
    )]
    #[test]
    fn academy_spellbook_heightens_the_area_center_save_and_pushes_failed_non_center_target() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut ruleset_catalog = campaign.ruleset.catalog.clone();
        let constitution = ContentId::new("core.ability.constitution").unwrap();
        let forced_failure = ContentId::new("test.condition.auto-fail-constitution").unwrap();
        ruleset_catalog
            .conditions
            .push(storyforge_core::ConditionDefinition {
                id: forced_failure.clone(),
                title: "Test Constitution failure".to_owned(),
                description: "Forces the target's Constitution save to fail.".to_owned(),
                prevents_actions: false,
                prevents_hostile_actions: false,
                ends_when_harmed_by_player: false,
                attack_rolls_against: None,
                attack_rolls_by: None,
                auto_fail_saves: vec![constitution.clone()],
                disadvantage_on_saves: Vec::new(),
                saving_throw_damage_adjustment: None,
                tags: Vec::new(),
                saving_throw_advantage_against: Vec::new(),
                sustained_action: None,
                movement_restriction: None,
                armor_class_modifier: None,
                saving_throw_modifiers: std::collections::BTreeMap::new(),
                movement_trigger: None,
                action_escape_ability: None,
                stabilization_check: None,
            });
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 5,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(constitution.clone(), 127);
        state.combat = Some(CombatState::from_setup(setup));
        state
            .combat
            .as_mut()
            .unwrap()
            .conditions
            .push(storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: forced_failure,
                source_spell: None,
                source_spell_level: None,
                rounds_remaining: 1,
                ends_on_save: None,
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            });
        state.player_character = Some(crate::headless_character(30));
        let expulso = ContentId::new("ww.spell.expulso").unwrap();
        let heightened = ContentId::new("ww.metamagic.heightened-spell").unwrap();
        let sorcery_points = ContentId::new("ww.resource.sorcery_points").unwrap();
        ruleset_catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == expulso)
            .expect("Expulso should exist in the Academy ruleset")
            .effects
            .push(storyforge_core::SpellEffect::SavingThrow {
                ability: constitution,
                on_success: vec![storyforge_core::SpellEffect::Damage {
                    dice: vec![storyforge_core::DiceGroup { count: 1, sides: 4 }],
                    damage_type: ContentId::new("ww.damage.fire").unwrap(),
                    double_damage_to_magic_resistance: false,
                }],
                on_failure: vec![storyforge_core::SpellEffect::Damage {
                    dice: vec![storyforge_core::DiceGroup { count: 1, sides: 4 }],
                    damage_type: ContentId::new("ww.damage.fire").unwrap(),
                    double_damage_to_magic_resistance: false,
                }],
                half_damage_on_success: false,
                upcast: Vec::new(),
            });
        let character = state.character.as_mut().unwrap();
        character.classes[0].level = 7;
        character.spellcasting.known_spells.push(expulso.clone());
        character.selections.insert(
            ContentId::new("ww.category.metamagic").unwrap(),
            vec![heightened.clone()],
        );
        character.resources.insert(
            sorcery_points.clone(),
            CharacterResource {
                current: 3,
                maximum: 3,
            },
        );
        character.spellcasting.slots.insert(
            4,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let replay_base = state.clone();
        let replay_event_count = state.event_log.len();
        let (inventory_rules, _, loot_rules, crafting_rules) =
            super::campaign_runtime_rules(campaign).expect("campaign runtime rules should load");
        app.engine = GameEngine::new_with_crafting_rules(
            state,
            42,
            inventory_rules.clone(),
            ruleset_catalog.clone(),
            loot_rules.clone(),
            storyforge_core::MagicRules::default(),
            crafting_rules,
        );

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == expulso)
            .expect("Expulso should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        app.spellbook_cast_metamagic_options.push(heightened);
        assert!(
            app.spellbook_cast_metamagic_summary()
                .is_some_and(|summary| summary.contains("Heightened Spell (3 Sorcery Points)"))
        );
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("10-ft radius"));
        assert!(preview.contains("constitution save against spell save DC"));
        assert!(preview.contains("5d8 ww.damage.thunder"));
        assert!(preview.contains("pushes non-center creatures 10 ft away"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert_eq!(
            state.character.as_ref().unwrap().resources[&sorcery_points].current,
            0
        );
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.applications.len(), 2);
        let storyforge_core::SpellEffectApplication::Area {
            center, targets, ..
        } = &cast.applications[0]
        else {
            panic!("Expulso should record an area application")
        };
        assert_eq!(*center, CombatTarget::Enemy);
        assert_eq!(targets.len(), 2);
        let center_target = targets
            .iter()
            .find(|target| target.target == CombatTarget::Enemy)
            .unwrap();
        assert!(center_target.push.is_none());
        let [
            storyforge_core::SpellEffectApplication::SavingThrow {
                roll: center_roll,
                roll_mode: center_mode,
                success: true,
                ..
            },
        ] = center_target.effects.as_slice()
        else {
            panic!("the selected area center should resolve its saving throw")
        };
        assert_eq!(*center_mode, storyforge_core::RollMode::Disadvantage);
        assert_eq!(
            center_roll.request.mode,
            storyforge_core::RollMode::Disadvantage
        );
        assert_eq!(center_roll.dice.len(), 2);
        assert_eq!(center_roll.dice.iter().filter(|die| die.kept).count(), 1);
        assert!(
            matches!(
                cast.applications.get(1),
                Some(storyforge_core::SpellEffectApplication::SavingThrow {
                    roll_mode: storyforge_core::RollMode::Normal,
                    roll,
                    ..
                }) if roll.request.mode == storyforge_core::RollMode::Normal
            ),
            "only the selected target's first save should have disadvantage"
        );
        let pushed_target = targets
            .iter()
            .find(|target| target.target == CombatTarget::Player)
            .unwrap();
        assert!(matches!(
            pushed_target.effects.as_slice(),
            [storyforge_core::SpellEffectApplication::SavingThrow {
                roll: player_roll,
                roll_mode: player_mode,
                success: false,
                effects,
                ..
            }]
                if matches!(effects.as_slice(),
                    [storyforge_core::SpellEffectApplication::Damage { half_damage: false, .. }])
                    && *player_mode == storyforge_core::RollMode::Normal
                    && player_roll.request.mode == storyforge_core::RollMode::Normal
                    && player_roll.dice.len() == 1
        ));
        assert!(matches!(
            pushed_target.push,
            Some(storyforge_core::AreaPushApplication {
                pushed_feet: 10,
                previous_distance_feet: 5,
                current_distance_feet: 15,
            })
        ));
        assert_eq!(
            state
                .combat
                .as_ref()
                .unwrap()
                .setup
                .opponent
                .unwrap()
                .distance_feet,
            15
        );

        let replay_events = state.event_log[replay_event_count..].to_vec();
        let mut replayed = replay_base.clone();
        storyforge_core::apply_events_with_magic_rules(
            &mut replayed,
            &replay_events,
            &inventory_rules,
            &loot_rules,
            &ruleset_catalog,
            &storyforge_core::MagicRules::default(),
        );
        assert_eq!(replayed.combat, state.combat);
        assert_eq!(replayed.character, state.character);
        assert_eq!(replayed.rng_counter, state.rng_counter);

        let mut forged = replay_events;
        let GameEvent::TargetedSpellCast(cast) = &mut forged[0] else {
            panic!("the cast should be the first replay event")
        };
        let storyforge_core::SpellEffectApplication::Area { targets, .. } =
            &mut cast.applications[0]
        else {
            panic!("Expulso should replay an area application")
        };
        let center = targets
            .iter_mut()
            .find(|target| target.target == CombatTarget::Enemy)
            .unwrap();
        let [storyforge_core::SpellEffectApplication::SavingThrow { roll_mode, .. }] =
            center.effects.as_mut_slice()
        else {
            panic!("the center target should retain its saving throw")
        };
        *roll_mode = storyforge_core::RollMode::Normal;
        let mut rejected = replay_base;
        storyforge_core::apply_events_with_magic_rules(
            &mut rejected,
            &forged,
            &inventory_rules,
            &loot_rules,
            &ruleset_catalog,
            &storyforge_core::MagicRules::default(),
        );
        assert_eq!(
            rejected.character.as_ref().unwrap().resources[&sorcery_points].current,
            3
        );
        assert_eq!(
            rejected
                .combat
                .unwrap()
                .setup
                .opponent
                .unwrap()
                .distance_feet,
            5
        );
        assert_eq!(rejected.rng_counter, 0);
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_devicto_as_a_targeted_cantrip() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let devicto = ContentId::new("ww.spell.devicto").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(devicto.clone());
        state.character.as_mut().unwrap().spellcasting.slots.clear();
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == devicto)
            .expect("Devicto should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("ranged spell attack"));
        assert!(preview.contains("1d6"));
        assert!(preview.contains("ww.damage.force"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert!(state.combat.as_ref().unwrap().enemy_hp < 1_000);
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        assert!(matches!(
            cast.magic_events.as_slice(),
            [storyforge_core::MagicEvent::SpellCastResolved { resolution }]
                if resolution.slot_level.is_none()
                    && matches!(resolution.effects.as_slice(),
                        [SpellEffect::RangedSpellAttack { on_hit, .. }]
                            if matches!(on_hit.as_slice(),
                                [SpellEffect::Damage { dice, damage_type, .. }]
                                    if dice == &[DiceGroup { count: 1, sides: 6 }]
                                        && damage_type.as_str() == "ww.damage.force"))
        ));
        assert!(
            state
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots
                .is_empty()
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(saved.payload.dice_log.len() >= 2);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the playthrough checks the restraining spell, half-speed approach, and skipped attack together"
    )]
    #[test]
    fn academy_spellbook_casts_rictusempra_and_skips_the_opponent_response() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let rictusempra = ContentId::new("ww.spell.rictusempra").unwrap();
        let character = state.character.as_mut().unwrap();
        character
            .spellcasting
            .known_spells
            .push(rictusempra.clone());
        character.spellcasting.slots.insert(
            1,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == rictusempra)
            .expect("Rictusempra should appear in the spellbook");
        assert!(
            app.spellbook_entries()[app.spellbook_selected]
                .description
                .contains("half speed")
        );
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("ranged spell attack"));
        assert!(preview.contains("ww.condition.rictusempra"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::RangedSpellAttack {
                hit: true,
                on_hit,
                ..
            }] if matches!(on_hit.as_slice(),
                [storyforge_core::SpellEffectApplication::ConditionsChanged { condition, .. }]
                    if condition.as_str() == "ww.condition.rictusempra")
        ));
        assert!(state.combat.as_ref().unwrap().conditions.is_empty());
        assert!(state.combat.as_ref().unwrap().round > 1);
        assert!(!state.event_log.iter().any(|event| matches!(
            event,
            GameEvent::DiceRolled { roll } if roll.request.label == "Rain Wraith attack"
        )));
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&1].current,
            0
        );
        assert_eq!(
            state
                .combat
                .as_ref()
                .unwrap()
                .setup
                .opponent
                .as_ref()
                .unwrap()
                .distance_feet,
            45
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_locomotor_wibbly_and_applies_prone_on_hit() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let locomotor_wibbly = ContentId::new("ww.spell.locomotor-wibbly").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(locomotor_wibbly.clone());
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == locomotor_wibbly)
            .expect("Locomotor Wibbly should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert!(
            app.spellbook_cast_preview_text()
                .unwrap()
                .contains("ranged spell attack")
        );
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::RangedSpellAttack {
                hit: true,
                on_hit,
                ..
            }] if matches!(on_hit.as_slice(),
                [storyforge_core::SpellEffectApplication::ConditionsChanged { condition, .. }]
                    if condition.as_str() == "ww.condition.petrificus-prone")
        ));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spellbook_casts_genu_recurvatum_and_halves_opponent_movement() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let genu_recurvatum = ContentId::new("ww.spell.genu-recurvatum").unwrap();
        state
            .character
            .as_mut()
            .unwrap()
            .spellcasting
            .known_spells
            .push(genu_recurvatum.clone());
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == genu_recurvatum)
            .expect("Genu Recurvatum should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("ranged spell attack"));
        assert!(preview.contains("ww.condition.genu-recurvatum"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert!(matches!(
            cast.applications.as_slice(),
            [storyforge_core::SpellEffectApplication::RangedSpellAttack {
                hit: true,
                on_hit,
                ..
            }] if matches!(on_hit.as_slice(),
                [storyforge_core::SpellEffectApplication::ConditionsChanged { condition, .. }]
                    if condition.as_str() == "ww.condition.genu-recurvatum")
        ));
        let combat = state.combat.as_ref().unwrap();
        assert!(combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Enemy
                && condition.condition.as_str() == "ww.condition.genu-recurvatum"
                && condition.rounds_remaining == 9
        }));
        assert_eq!(
            combat.setup.opponent.unwrap().distance_feet,
            45,
            "the opponent should approach by half its authored 30-foot speed"
        );
        assert!(state.event_log.iter().any(|event| matches!(
            event,
            GameEvent::CombatMoved {
                actor: storyforge_core::CombatActor::Enemy,
                previous_distance_feet: 60,
                current_distance_feet: 45,
                ..
            }
        )));
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the playthrough checks upcast damage, condition timing, and save resume together"
    )]
    #[test]
    fn academy_spellbook_casts_densaugeo_with_upcast_disadvantage_and_resumes() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.intellect", None);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should have a duel setup");
        setup.enemy_hp = 1_000;
        setup.enemy_ac = 0;
        setup.enemy_attack_bonus = -20;
        setup.victory_target = None;
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,

            hostile: true,

            attracted_to_character: false,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(1));
        let densaugeo = ContentId::new("ww.spell.densaugeo").unwrap();
        let spellcasting = &mut state.character.as_mut().unwrap().spellcasting;
        spellcasting.known_spells.push(densaugeo.clone());
        spellcasting.slots.clear();
        for slot in [1, 2] {
            spellcasting.slots.insert(
                slot,
                CharacterResource {
                    current: 1,
                    maximum: 1,
                },
            );
        }
        app.engine = campaign_engine(state, campaign).expect("campaign rules should build");

        app.update(UiAction::OpenSpellbook);
        app.spellbook_selected = app
            .spellbook_entries()
            .iter()
            .position(|spell| spell.id == densaugeo)
            .expect("Densaugeo should appear in the spellbook");
        app.update(UiAction::CastSpell);
        assert!(app.spellbook_casting());
        assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("ranged spell attack"));
        assert!(preview.contains("2d8"));
        assert!(preview.contains("ww.damage.psychic"));

        app.update(UiAction::MoveRight);
        assert_eq!(app.spellbook_cast_slot, Some(2));
        let preview = app.spellbook_cast_preview_text().unwrap();
        assert!(preview.contains("1d8"));
        app.update(UiAction::Confirm);

        let state = app.engine.state();
        assert!(state.combat.as_ref().unwrap().enemy_hp < 1_000);
        assert!(state.combat.as_ref().unwrap().conditions.is_empty());
        assert!(app.dice_tray.history.iter().any(|roll| {
            roll.request.label == "Rain Wraith attack"
                && roll.request.mode == storyforge_core::RollMode::Disadvantage
        }));
        let cast = state
            .event_log
            .iter()
            .find_map(|event| match event {
                GameEvent::TargetedSpellCast(cast) => Some(cast),
                _ => None,
            })
            .expect("the spellbook should record the cast");
        assert_eq!(cast.target, CombatTarget::Enemy);
        let resolution = cast
            .magic_events
            .iter()
            .find_map(|event| match event {
                storyforge_core::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                _ => None,
            })
            .expect("the cast event should include its resolved spell");
        assert_eq!(resolution.slot_level, Some(2));
        assert!(matches!(
            resolution.effects.as_slice(),
            [SpellEffect::RangedSpellAttack { on_hit, .. }]
                if matches!(on_hit.as_slice(),
                    [
                        SpellEffect::Damage { dice: base, damage_type: base_type, .. },
                        SpellEffect::ApplyCondition { condition, rounds: 1, .. },
                        SpellEffect::Damage { dice: extra, damage_type: extra_type, .. }
                    ] if base == &[DiceGroup { count: 2, sides: 8 }]
                        && base_type.as_str() == "ww.damage.psychic"
                        && condition.as_str() == "ww.condition.densaugeo"
                        && extra == &[DiceGroup { count: 1, sides: 8 }]
                        && extra_type.as_str() == "ww.damage.psychic")
        ));
        let slots = &state.character.as_ref().unwrap().spellcasting.slots;
        assert_eq!(slots[&1].current, 1);
        assert_eq!(slots[&2].current, 0);

        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat, state.combat);
        assert!(saved.payload.dice_log.len() >= 4);
        assert_eq!(
            saved
                .payload
                .game
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .slots[&2]
                .current,
            0
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_seal_reward_unlocks_level_up_and_survives_resume() {
        use crate::action::UiAction;

        let (mut app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.active_scene = ContentId::new("academy.scene.duel-victory").unwrap();
        state.scene_history.push(state.active_scene.clone());
        state.character.as_mut().unwrap().experience = 0;
        app.engine = campaign_engine(state, campaign).unwrap();

        app.update(UiAction::OpenLevelUp);
        assert!(app.level_up.is_none());
        assert!(
            app.level_up_message
                .as_deref()
                .unwrap()
                .contains("requires 300 XP")
        );
        app.update(UiAction::Back);
        app.update(UiAction::Confirm);
        assert_eq!(app.engine.state().total_experience(), Some(300));
        assert_eq!(
            app.engine.state().active_scene.as_str(),
            "academy.scene.debug-end"
        );

        app.update(UiAction::OpenLevelUp);
        app.update(UiAction::Confirm);
        app.update(UiAction::CycleSelectionMode);
        app.update(UiAction::CycleSelectionMode);
        assert_eq!(app.level_up.as_ref().unwrap().mode, LevelUpMode::Review);
        assert_eq!(
            app.engine.state().character.as_ref().unwrap().total_level(),
            1
        );
        app.update(UiAction::Confirm);
        assert_eq!(app.screen, Screen::Story);

        let resumed = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        let state = &resumed.payload.game;
        assert_eq!(state.total_experience(), Some(300));
        assert_eq!(state.character.as_ref().unwrap().total_level(), 2);
        assert!(
            state
                .claimed_experience_awards
                .contains(&ContentId::new("academy.xp.brass-seal").unwrap())
        );
        app.update(UiAction::OpenCharacter);
        let backend = ratatui::backend::TestBackend::new(160, 48);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|frame| crate::ui::render(frame, &app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        assert!((0..buffer.area.height).any(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
                .contains("Experience: 300 / 900 XP")
        }));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_xp_upgrade_credits_a_previous_brass_seal_claim() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 0;
        state
            .scene_history
            .push(ContentId::new("academy.scene.duel-victory").unwrap());
        state.active_scene = ContentId::new("academy.scene.debug-end").unwrap();
        state.event_log.push(GameEvent::SceneChoiceResolved {
            choice_id: "victory-continue".to_owned(),
        });
        let mut previous = save_envelope(
            state,
            "f2c7554e6762a2ba54cbd9af0d60469148555b5d5c648b77f512e7fc49b9668b",
        );
        previous.ruleset_version = "1.4-storyforge.24".to_owned();
        previous.ruleset_fingerprint =
            "14117403a007541dc5323e81f2f9213f1b9e2c32a5ea8f3b3518c9832ec7687b".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let saved = upgraded.envelope.unwrap();
        assert_eq!(saved.payload.game.total_experience(), Some(300));
        assert_eq!(
            saved.payload.game.active_scene,
            previous.payload.game.active_scene
        );
        fs::write(&path, ron::ser::to_string(&saved).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.unwrap();
        assert_eq!(resumed.payload.game.total_experience(), Some(300));
        assert_eq!(resumed.payload.game.claimed_experience_awards.len(), 1);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_version_52_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "1506bf6a95f68e262a14f4e7e72e5f4291b84b09f6153511a3bafe07f4e66e75",
        );
        previous.ruleset_version = "1.4-storyforge.52".to_owned();
        previous.ruleset_fingerprint =
            "e57c5470087b8bb341812ef94efea97abf295a96d7ab6aad1971d4475fb2ae4c".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.52",
            "1.4-storyforge.53",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.52",
            "1.4-storyforge.53",
        ));
    }

    #[test]
    fn academy_version_53_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "22c27e0911d2f76d8551dc58e233c3135442da93f48c9d0f148de98e745dbc95",
        );
        previous.ruleset_version = "1.4-storyforge.53".to_owned();
        previous.ruleset_fingerprint =
            "2554b2b82e669bca4bbf05fb932133e42933c8d0985c6639febab5d2c7bc0f05".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.53",
            "1.4-storyforge.54",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.53",
            "1.4-storyforge.54",
        ));
    }

    #[test]
    fn academy_version_54_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "f99521d15163875b915f2f07b326610e98ba3a52373879a2b915864adc31b0c9",
        );
        previous.ruleset_version = "1.4-storyforge.54".to_owned();
        previous.ruleset_fingerprint =
            "f19665e1e4dd8248bdcd271d0458a9aa8d73a13e28c4ea9dba9fdf7dd3394e66".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.54",
            "1.4-storyforge.55",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.54",
            "1.4-storyforge.55",
        ));
    }

    #[test]
    fn academy_version_55_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "4ec676f73d5b08d05316518a2b554ec7341504fd0bc4c7a3088d13b630394be9",
        );
        previous.ruleset_version = "1.4-storyforge.55".to_owned();
        previous.ruleset_fingerprint =
            "ddb15bb050aa79d38ff2476304365ecf080a1b4aa2e326d4817a78cd4c0369f2".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.55",
            "1.4-storyforge.56",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.55",
            "1.4-storyforge.56",
        ));
    }

    #[test]
    fn academy_version_56_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "43e1cfd947c3621176f43fb394d992a507131681bfff9df5ac4041b60c4080c8",
        );
        previous.ruleset_version = "1.4-storyforge.56".to_owned();
        previous.ruleset_fingerprint =
            "3f6d4d6e8fc228678f959e4c6d8d4bb0621ddf0dad3efb3393345b0771a8e17c".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.56",
            "1.4-storyforge.57",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.56",
            "1.4-storyforge.57",
        ));
    }

    #[test]
    fn academy_version_57_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "b12ef6c6a82cad8e68fbcc6c5c63c784217bdb55f0f1c65f3d93320e93582076",
        );
        previous.ruleset_version = "1.4-storyforge.57".to_owned();
        previous.ruleset_fingerprint =
            "cbb9185d64ad561f4fbdbb94d29fd4e43abecdceb3de0cd8e105899761001bab".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.57",
            "1.4-storyforge.58",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.57",
            "1.4-storyforge.58",
        ));
    }

    #[test]
    fn academy_version_58_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222",
        );
        previous.ruleset_version = "1.4-storyforge.58".to_owned();
        previous.ruleset_fingerprint =
            "3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.58",
            "1.4-storyforge.59",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.58",
            "1.4-storyforge.59",
        ));
    }

    #[test]
    fn academy_version_59_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7",
        );
        previous.ruleset_version = "1.4-storyforge.59".to_owned();
        previous.ruleset_fingerprint =
            "89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.59",
            "1.4-storyforge.60",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.59",
            "1.4-storyforge.60",
        ));
    }

    #[test]
    fn academy_version_60_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "9b82a196f3b1e0f9c10f658f52c394604d88265c2abec7b8b75fb36fc90f833b",
        );
        previous.ruleset_version = "1.4-storyforge.60".to_owned();
        previous.ruleset_fingerprint =
            "9f456986b82e65c4ee1d0161437ce12309a8eb3fd06e187a7c6a2b8924cf6fa4".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.60",
            "1.4-storyforge.61",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.60",
            "1.4-storyforge.61",
        ));
    }

    #[test]
    fn academy_version_61_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb",
        );
        previous.ruleset_version = "1.4-storyforge.61".to_owned();
        previous.ruleset_fingerprint =
            "7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.61",
            "1.4-storyforge.62",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.61",
            "1.4-storyforge.62",
        ));
    }

    #[test]
    fn academy_version_62_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5",
        );
        previous.ruleset_version = "1.4-storyforge.62".to_owned();
        previous.ruleset_fingerprint =
            "025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.62",
            "1.4-storyforge.63",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.62",
            "1.4-storyforge.63",
        ));
    }

    #[test]
    fn academy_version_63_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "22750a644b59e45391125dc01123748d652f5807c2a2a44d92556df536f81cf1",
        );
        previous.ruleset_version = "1.4-storyforge.63".to_owned();
        previous.ruleset_fingerprint =
            "aa57b041f3f1c37929e9f37c649b3df5214f3ac9fcd506ac3ae366df869da38b".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.63",
            "1.4-storyforge.64",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.63",
            "1.4-storyforge.64",
        ));
    }

    #[test]
    fn academy_version_68_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "6c1c3abcf7c09094abaa197eaf6f17d26f0264d471ce4ca0f359217e34cee17a",
        );
        previous.ruleset_version = "1.4-storyforge.68".to_owned();
        previous.ruleset_fingerprint =
            "7b8b4c627e773b1d372a9773f9fa1feded9c250b1e1562cbeb190a74bc8740fe".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.68",
            "1.4-storyforge.69",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.68",
            "1.4-storyforge.69",
        ));
    }

    #[test]
    fn academy_version_69_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "8af6e130ce74f92f9f75289ab7113804044af118e445691b1e176c7ff14ca5b0",
        );
        previous.ruleset_version = "1.4-storyforge.69".to_owned();
        previous.ruleset_fingerprint =
            "f9c104039d9b80b78797a518f4aef62674c1c7d27a1ef09284e845a6f5118d83".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.69",
            "1.4-storyforge.70",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.69",
            "1.4-storyforge.70",
        ));
    }

    #[test]
    fn academy_version_70_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "88e6deb70d8cf7031e0bb7e99ec342013588defd547857d414b4d4aef9194a2d",
        );
        previous.ruleset_version = "1.4-storyforge.70".to_owned();
        previous.ruleset_fingerprint =
            "deb37293a43ace3831f9af4dd1d73b96bf1d46d7452732bb3651806498c7a7f9".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.70",
            "1.4-storyforge.71",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.70",
            "1.4-storyforge.71",
        ));
    }

    #[test]
    fn academy_version_71_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "5bae3abbffb739b27558a7c84c37eb9feb37ceb2ffeb3751b89af6370f3ba42a",
        );
        previous.ruleset_version = "1.4-storyforge.71".to_owned();
        previous.ruleset_fingerprint =
            "c5efbdfeb356f3b8c6d6403d0ca3919ecb2fcf369107cd5ad4aee72b480157a0".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.71",
            "1.4-storyforge.72",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.71",
            "1.4-storyforge.72",
        ));
    }

    #[test]
    fn academy_version_72_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "10e8d0761f860187b5a06d852b41cf64e8a0be09196ddf53b5cd7c3976d5dd7b",
        );
        previous.ruleset_version = "1.4-storyforge.72".to_owned();
        previous.ruleset_fingerprint =
            "45e561dbdeb07754c9d2bdac4b02d5ed8f88424f82d3e68f63402a4be7979e58".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.72",
            "1.4-storyforge.73",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.72",
            "1.4-storyforge.73",
        ));
    }

    #[test]
    fn academy_version_73_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "b7bc31f39b3f873973a9702a2e06d4c5fd797c19d72c226f3ab91bca0a041af8",
        );
        previous.ruleset_version = "1.4-storyforge.73".to_owned();
        previous.ruleset_fingerprint =
            "b881f19f85a84f32619c53f0d949bc9a9259b839a42c4f335dec3f407c3f435a".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.73",
            "1.4-storyforge.74",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.73",
            "1.4-storyforge.74",
        ));
    }

    #[test]
    fn academy_version_74_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "6855257b765c58e8bc808d984dd3db91c0fecfdd281e21f950cb2eac747f14fe",
        );
        previous.ruleset_version = "1.4-storyforge.74".to_owned();
        previous.ruleset_fingerprint =
            "4f1d330cfc9dba535b6ef8ebd460ce87ec8c556d7b00b953aa667e2aafa1e36a".to_owned();
        assert_eq!(
            previous.ruleset_fingerprint,
            "4f1d330cfc9dba535b6ef8ebd460ce87ec8c556d7b00b953aa667e2aafa1e36a"
        );
        assert_eq!(
            previous.content_fingerprint,
            "6855257b765c58e8bc808d984dd3db91c0fecfdd281e21f950cb2eac747f14fe"
        );
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.74",
            "1.4-storyforge.75",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.74",
            "1.4-storyforge.75",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.74",
            "1.4-storyforge.75",
        ));
    }

    #[test]
    fn academy_version_75_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "f0a0e808e302bb55ca5afc88627aa225adbe1952da7c53411bf1656a3d5e1932",
        );
        previous.ruleset_version = "1.4-storyforge.75".to_owned();
        previous.ruleset_fingerprint =
            "f61bd429865ef3191c98b045a8ff6b58d4316e30b8434c6857d7eba3b30c77c6".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.75",
            "1.4-storyforge.76",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.75",
            "1.4-storyforge.76",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.75",
            "1.4-storyforge.76",
        ));
    }

    #[test]
    fn academy_version_76_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889",
        );
        previous.ruleset_version = "1.4-storyforge.76".to_owned();
        previous.ruleset_fingerprint =
            "ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.76",
            "1.4-storyforge.77",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.76",
            "1.4-storyforge.77",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.76",
            "1.4-storyforge.77",
        ));
    }

    #[test]
    fn academy_version_77_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "7b62f2666e8444720582ec06c894ef6dc173424f3cdfdb0d40ee7712816d98c7",
        );
        previous.ruleset_version = "1.4-storyforge.77".to_owned();
        previous.ruleset_fingerprint =
            "9efd18c97c0963982c09730cf42bbb3272d9ed925b89ef7d56120bac757c8162".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.77",
            "1.4-storyforge.78",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.77",
            "1.4-storyforge.78",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.77",
            "1.4-storyforge.78",
        ));
    }

    #[test]
    fn academy_version_78_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec",
        );
        previous.ruleset_version = "1.4-storyforge.78".to_owned();
        previous.ruleset_fingerprint =
            "7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.78",
            "1.4-storyforge.79",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.78",
            "1.4-storyforge.79",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.78",
            "1.4-storyforge.79",
        ));
    }

    #[test]
    fn academy_version_79_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51",
        );
        previous.ruleset_version = "1.4-storyforge.79".to_owned();
        previous.ruleset_fingerprint =
            "4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.79",
            "1.4-storyforge.80",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.79",
            "1.4-storyforge.80",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.79",
            "1.4-storyforge.80",
        ));
    }

    #[test]
    fn academy_version_80_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "6564ed3b6856486719ccf29f5b1ae015b8ef5fd8b87e90559a500f31977362f",
        );
        previous.ruleset_version = "1.4-storyforge.80".to_owned();
        previous.ruleset_fingerprint =
            "e45bd92b1ae25d25687f5fffd66aacac66798343a0d964fd4785457d27f1f283".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.80",
            "1.4-storyforge.81",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.80",
            "1.4-storyforge.81",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.80",
            "1.4-storyforge.81",
        ));
    }

    #[test]
    fn academy_version_81_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "6425a0c0c84c6fef968f107184f41287d956044adb3fe313c7f6ae2d51bb8b99",
        );
        previous.ruleset_version = "1.4-storyforge.81".to_owned();
        previous.ruleset_fingerprint =
            "7e3adfda55f41a64478539f566d5048c307ec50ce78b39fc9019ebd6643f677e".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.81",
            "1.4-storyforge.82",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.81",
            "1.4-storyforge.82",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.81",
            "1.4-storyforge.82",
        ));
    }

    #[test]
    fn academy_version_83_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e",
        );
        previous.ruleset_version = "1.4-storyforge.83".to_owned();
        previous.ruleset_fingerprint =
            "a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.83",
            "1.4-storyforge.84",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.83",
            "1.4-storyforge.84",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.83",
            "1.4-storyforge.84",
        ));
    }

    #[test]
    fn academy_version_85_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "d1c27815cac515efd200e4974d797e48d8fa9f407067f536ca043abde8ae0c93",
        );
        previous.ruleset_version = "1.4-storyforge.85".to_owned();
        previous.ruleset_fingerprint =
            "40a7630fbbd1d17e729b410c1a413ba396932b950e7e0f9c803809266be112".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.85",
            "1.4-storyforge.86",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.85",
            "1.4-storyforge.86",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.85",
            "1.4-storyforge.86",
        ));
    }

    #[test]
    fn academy_version_87_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "cfe250a73eb3704adb59ce5be5e7344ff61cbabe9a088eeb4bcab9f14f288eb8",
        );
        previous.ruleset_version = "1.4-storyforge.87".to_owned();
        previous.ruleset_fingerprint =
            "dcb576f7ccd6e27c499059fb9c83434bb14db0138c4635c00fb3824c8c106671".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.87",
            "1.4-storyforge.88",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.87",
            "1.4-storyforge.88",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.87",
            "1.4-storyforge.88",
        ));
    }

    #[test]
    fn academy_version_88_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33",
        );
        previous.ruleset_version = "1.4-storyforge.88".to_owned();
        previous.ruleset_fingerprint =
            "d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.88",
            "1.4-storyforge.89",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.88",
            "1.4-storyforge.89",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.88",
            "1.4-storyforge.89",
        ));
    }

    #[test]
    fn academy_version_90_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2",
        );
        previous.ruleset_version = "1.4-storyforge.90".to_owned();
        previous.ruleset_fingerprint =
            "c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.90",
            "1.4-storyforge.91",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.90",
            "1.4-storyforge.91",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.90",
            "1.4-storyforge.91",
        ));
    }

    #[test]
    fn academy_version_89_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6",
        );
        previous.ruleset_version = "1.4-storyforge.89".to_owned();
        previous.ruleset_fingerprint =
            "708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.89",
            "1.4-storyforge.90",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.89",
            "1.4-storyforge.90",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.89",
            "1.4-storyforge.90",
        ));
    }

    #[test]
    fn academy_version_86_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "6d006d76935af06980f55b257a059058e1709fc6c934c090e30c9ac3a3307d5c",
        );
        previous.ruleset_version = "1.4-storyforge.86".to_owned();
        previous.ruleset_fingerprint =
            "367b708b89673ff652b626b389cee6d6f40e5fc4239daffc3985824a727d5159".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.86",
            "1.4-storyforge.87",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.86",
            "1.4-storyforge.87",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.86",
            "1.4-storyforge.87",
        ));
    }

    #[test]
    fn academy_version_84_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "12ff286b6ac265d2c4ad4f2ef584de472b40d4b00c540dcb0df39004e34ce978",
        );
        previous.ruleset_version = "1.4-storyforge.84".to_owned();
        previous.ruleset_fingerprint =
            "da3760e734f25807a6dad2bc2a56c1849786ee8e65d7dfa3d61dc320fa9eaa32".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.84",
            "1.4-storyforge.85",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.84",
            "1.4-storyforge.85",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.84",
            "1.4-storyforge.85",
        ));
    }

    #[test]
    fn academy_version_82_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab",
        );
        previous.ruleset_version = "1.4-storyforge.82".to_owned();
        previous.ruleset_fingerprint =
            "aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.82",
            "1.4-storyforge.83",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.82",
            "1.4-storyforge.83",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.82",
            "1.4-storyforge.83",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_79_to_80_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.79",
            "1.4-storyforge.80",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.78",
            "1.4-storyforge.80",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.79",
            "1.4-storyforge.80",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_80_to_81_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.80",
            "1.4-storyforge.81",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.79",
            "1.4-storyforge.81",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.80",
            "1.4-storyforge.81",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_82_to_83_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.82",
            "1.4-storyforge.83",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.81",
            "1.4-storyforge.83",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.82",
            "1.4-storyforge.83",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_83_to_84_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.83",
            "1.4-storyforge.84",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.82",
            "1.4-storyforge.84",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.83",
            "1.4-storyforge.84",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_77_to_78_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.77",
            "1.4-storyforge.78",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.76",
            "1.4-storyforge.78",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.77",
            "1.4-storyforge.78",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_76_to_77_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.76",
            "1.4-storyforge.77",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.75",
            "1.4-storyforge.77",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.76",
            "1.4-storyforge.77",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_69_to_70_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.69",
            "1.4-storyforge.70",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.68",
            "1.4-storyforge.70",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.75",
            "1.4-storyforge.76",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_72_to_73_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.72",
            "1.4-storyforge.73",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_73_to_74_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.73",
            "1.4-storyforge.74",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.72",
            "1.4-storyforge.74",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_74_to_75_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.74",
            "1.4-storyforge.75",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.73",
            "1.4-storyforge.75",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_75_to_76_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.75",
            "1.4-storyforge.76",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.74",
            "1.4-storyforge.76",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_70_to_71_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.70",
            "1.4-storyforge.71",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.69",
            "1.4-storyforge.71",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.76",
            "1.4-storyforge.77",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_71_to_72_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.71",
            "1.4-storyforge.72",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.70",
            "1.4-storyforge.72",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.77",
            "1.4-storyforge.78",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_66_to_67_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.66",
            "1.4-storyforge.67",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.65",
            "1.4-storyforge.67",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_67_to_68_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.67",
            "1.4-storyforge.68",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.66",
            "1.4-storyforge.68",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_68_to_69_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.68",
            "1.4-storyforge.69",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.67",
            "1.4-storyforge.69",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.74",
            "1.4-storyforge.75",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_84_to_85_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.84",
            "1.4-storyforge.85",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.83",
            "1.4-storyforge.85",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_85_to_86_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.85",
            "1.4-storyforge.86",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.84",
            "1.4-storyforge.86",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_86_to_87_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.86",
            "1.4-storyforge.87",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.85",
            "1.4-storyforge.87",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_87_to_88_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.87",
            "1.4-storyforge.88",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.86",
            "1.4-storyforge.88",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_88_to_89_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.88",
            "1.4-storyforge.89",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.87",
            "1.4-storyforge.89",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.88",
            "1.4-storyforge.89",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_89_to_90_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.89",
            "1.4-storyforge.90",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.88",
            "1.4-storyforge.90",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.89",
            "1.4-storyforge.90",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_90_to_91_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.90",
            "1.4-storyforge.91",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.89",
            "1.4-storyforge.91",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.90",
            "1.4-storyforge.91",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_91_to_92_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.91",
            "1.4-storyforge.92",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.90",
            "1.4-storyforge.92",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.91",
            "1.4-storyforge.92",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_92_to_93_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.92",
            "1.4-storyforge.93",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.91",
            "1.4-storyforge.93",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.92",
            "1.4-storyforge.93",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_93_to_94_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.93",
            "1.4-storyforge.94",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.92",
            "1.4-storyforge.94",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.93",
            "1.4-storyforge.94",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_94_to_95_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.94",
            "1.4-storyforge.95",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.93",
            "1.4-storyforge.95",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.94",
            "1.4-storyforge.95",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_95_to_96_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.95",
            "1.4-storyforge.96",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.94",
            "1.4-storyforge.96",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.95",
            "1.4-storyforge.96",
        ));
    }

    #[test]
    fn academy_version_100_upgrade_requires_its_published_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040",
        );
        previous.ruleset_version = "1.4-storyforge.100".to_owned();
        previous.ruleset_fingerprint =
            "e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.100",
            "1.4-storyforge.101",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.100",
            "1.4-storyforge.101",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.100",
            "1.4-storyforge.101",
        ));
    }

    #[test]
    fn academy_100_save_upgrades_and_resumes_with_accelerated_recovery_pack() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040",
        );
        previous.ruleset_version = "1.4-storyforge.100".to_owned();
        previous.ruleset_fingerprint =
            "e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(
            upgraded.payload.game.player_character,
            before.player_character
        );
        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();

        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(
            resumed.payload.game.player_character,
            before.player_character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_108_forceful_magic_upgrade_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041",
        );
        previous.ruleset_version = "1.4-storyforge.108".to_owned();
        previous.ruleset_fingerprint =
            "5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.108",
            "1.4-storyforge.109",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.108",
            "1.4-storyforge.109",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.108",
            "1.4-storyforge.109",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(
            upgraded.payload.game.player_character,
            before.player_character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_109_protective_enchantments_upgrade_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "c4bb13169234097b6d3430a0d42bdc48eb936525f22a134c774b590165acc25b",
        );
        previous.ruleset_version = "1.4-storyforge.109".to_owned();
        previous.ruleset_fingerprint =
            "3f53f4b0cd0e3aa64bae77bcb2a90c450a6dd6d56279043ddcbd7a88ff4fe31c".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.109",
            "1.4-storyforge.110",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.109",
            "1.4-storyforge.110",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.109",
            "1.4-storyforge.110",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(
            upgraded.payload.game.player_character,
            before.player_character
        );

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(
            resumed.payload.game.player_character,
            before.player_character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_110_magical_adrenaline_upgrade_defaults_new_resources_and_resumes() {
        let (app, save_dir) = level_up_fixture(6);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let mut before = app.engine.state().clone();
        let feature_id = ContentId::new("ww.feature.school.jinxes.magical-adrenaline").unwrap();
        let hit_dice_id = ContentId::new("ww.resource.hit-dice").unwrap();
        let uses_id = ContentId::new("ww.resource.magical-adrenaline-uses").unwrap();
        let character = before.character.as_mut().expect("fixture has a character");
        character.features.insert(feature_id);
        character.resources.remove(&hit_dice_id);
        character.resources.remove(&uses_id);
        let mut previous = save_envelope(
            before.clone(),
            "82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d",
        );
        previous.ruleset_version = "1.4-storyforge.110".to_owned();
        previous.ruleset_fingerprint =
            "f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.110",
            "1.4-storyforge.111",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.110",
            "1.4-storyforge.111",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.110",
            "1.4-storyforge.111",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        let mut expected_character = before.character.clone().expect("fixture has a character");
        let spell_deflection = ContentId::new("ww.feature.willpower.spell-deflection").unwrap();
        expected_character.features.insert(spell_deflection.clone());
        expected_character
            .provenance
            .entry(spell_deflection.as_str().to_owned())
            .or_default()
            .push(ContentId::new("ww.casting.willpower").unwrap());
        assert_eq!(
            upgraded.payload.game.character,
            Some(expected_character.clone())
        );
        let character = upgraded
            .payload
            .game
            .character
            .as_ref()
            .expect("upgraded save keeps its character");
        let derived = derive_character(character, &campaign.ruleset.catalog)
            .expect("the upgraded character still derives");
        for resource_id in [&hit_dice_id, &uses_id] {
            let resource = derived.resources[resource_id];
            assert_eq!(resource.current, resource.maximum);
        }

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            Some(expected_character)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_111_flipendo_upgrade_requires_exact_fingerprints_and_resumes() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "9dc19a419ebdc7f863c702603ccda7227de4c95cac57f997737988dc77ddf584",
        );
        previous.ruleset_version = "1.4-storyforge.111".to_owned();
        previous.ruleset_fingerprint =
            "5c4b5b9b806f1a1240044dfc75ce79618052976ae8f3fc95e7606b66e6a29ce3".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.111",
            "1.4-storyforge.112",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.111",
            "1.4-storyforge.112",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.111",
            "1.4-storyforge.112",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_112_anapneo_upgrade_requires_its_exact_fingerprints() {
        let mut previous = save_envelope(
            GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
            "57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11",
        );
        previous.ruleset_version = "1.4-storyforge.112".to_owned();
        previous.ruleset_fingerprint =
            "6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.112",
            "1.4-storyforge.113",
        ));

        previous.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.112",
            "1.4-storyforge.113",
        ));
        previous.content_fingerprint.pop();
        previous.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.112",
            "1.4-storyforge.113",
        ));
    }

    #[test]
    fn academy_112_save_upgrades_and_resumes_with_anapneo_pack() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11",
        );
        previous.ruleset_version = "1.4-storyforge.112".to_owned();
        previous.ruleset_fingerprint =
            "6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(upgraded.payload.game.combat, before.combat);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(resumed.payload.game.combat, before.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_113_parseltongue_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "3aee006aa8ed55e599bf91b7db24774598f30697857de778dfded35cd121b8c2",
        );
        previous.ruleset_version = "1.4-storyforge.113".to_owned();
        previous.ruleset_fingerprint =
            "ffa847a223c87c2577eda7dbac56f4808b58303ef97b4fe60ab72548d6d8c1ba".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.113",
            "1.4-storyforge.114",
        ));
        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.113",
            "1.4-storyforge.114",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.113",
            "1.4-storyforge.114",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(upgraded.payload.game.combat, before.combat);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(resumed.payload.game.combat, before.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_114_language_sheet_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let mut before = app.engine.state().clone();
        let character = before
            .character
            .as_mut()
            .expect("fixture character is installed");
        character
            .selections
            .entry(ContentId::new("ww.category.feat").unwrap())
            .or_default()
            .push(ContentId::new("ww.feat.parseltongue").unwrap());
        character
            .features
            .insert(ContentId::new("ww.feature.feat.parseltongue").unwrap());
        character
            .proficiencies
            .entry(storyforge_core::ProficiencyDomain::Language)
            .or_default()
            .insert(ContentId::new("ww.language.parseltongue").unwrap());

        let mut previous = save_envelope(
            before.clone(),
            "6a12e397ef303d56c8d9676807bf3300e711e4c927dc61ab4992dbf60692461f",
        );
        previous.ruleset_version = "1.4-storyforge.114".to_owned();
        previous.ruleset_fingerprint =
            "51b9db01e16458a1fb899d8cd5956d1f6f669ccef8e35ae8ab14fb15aeabbff6".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.114",
            "1.4-storyforge.115",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.114",
            "1.4-storyforge.115",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.114",
            "1.4-storyforge.115",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(upgraded.payload.game.combat, before.combat);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        let resumed_character = resumed
            .payload
            .game
            .character
            .as_ref()
            .expect("Parseltongue character survives resume");
        assert!(
            resumed_character
                .proficiencies
                .get(&storyforge_core::ProficiencyDomain::Language)
                .is_some_and(|languages| {
                    languages.contains(&ContentId::new("ww.language.parseltongue").unwrap())
                })
        );
        assert_eq!(resumed.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_116_protego_runtime_description_upgrade_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066",
        );
        previous.ruleset_version = "1.4-storyforge.116".to_owned();
        previous.ruleset_fingerprint =
            "d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.116",
            "1.4-storyforge.117",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.116",
            "1.4-storyforge.117",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.116",
            "1.4-storyforge.117",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(upgraded.payload.game.combat, before.combat);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(resumed.payload.game.combat, before.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_115_protego_trigger_upgrade_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab",
        );
        previous.ruleset_version = "1.4-storyforge.115".to_owned();
        previous.ruleset_fingerprint =
            "faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.115",
            "1.4-storyforge.116",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.115",
            "1.4-storyforge.116",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.115",
            "1.4-storyforge.116",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(upgraded.payload.game.combat, before.combat);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(resumed.payload.game.combat, before.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_101_target_practice_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a",
        );
        previous.ruleset_version = "1.4-storyforge.101".to_owned();
        previous.ruleset_fingerprint =
            "851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.101",
            "1.4-storyforge.102",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.101",
            "1.4-storyforge.102",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.101",
            "1.4-storyforge.102",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);
        assert_eq!(
            upgraded.payload.game.player_character,
            before.player_character
        );

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.expect("rewritten save is resumable");
        assert_eq!(resumed.payload.game.character, before.character);
        assert_eq!(
            resumed.payload.game.player_character,
            before.player_character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_102_phoenix_song_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2",
        );
        previous.ruleset_version = "1.4-storyforge.102".to_owned();
        previous.ruleset_fingerprint =
            "99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.102",
            "1.4-storyforge.103",
        ));
        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.102",
            "1.4-storyforge.103",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.102",
            "1.4-storyforge.103",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_103_folio_bruti_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda",
        );
        previous.ruleset_version = "1.4-storyforge.103".to_owned();
        previous.ruleset_fingerprint =
            "c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.103",
            "1.4-storyforge.104",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.103",
            "1.4-storyforge.104",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.103",
            "1.4-storyforge.104",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_104_monster_hunting_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44",
        );
        previous.ruleset_version = "1.4-storyforge.104".to_owned();
        previous.ruleset_fingerprint =
            "088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.104",
            "1.4-storyforge.105",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.104",
            "1.4-storyforge.105",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.104",
            "1.4-storyforge.105",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn standalone_wands_wizards_version_100_to_101_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.100",
            "1.4-storyforge.101",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.99",
            "1.4-storyforge.101",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_101_to_102_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.101",
            "1.4-storyforge.102",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.100",
            "1.4-storyforge.102",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_102_to_103_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.102",
            "1.4-storyforge.103",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.101",
            "1.4-storyforge.103",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_105_to_106_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.105",
            "1.4-storyforge.106",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.104",
            "1.4-storyforge.106",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_106_to_107_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.106",
            "1.4-storyforge.107",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.105",
            "1.4-storyforge.107",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_107_to_108_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.107",
            "1.4-storyforge.108",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.106",
            "1.4-storyforge.108",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_108_to_109_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.108",
            "1.4-storyforge.109",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.107",
            "1.4-storyforge.109",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_109_to_110_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.109",
            "1.4-storyforge.110",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.108",
            "1.4-storyforge.110",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_110_to_111_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.110",
            "1.4-storyforge.111",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.109",
            "1.4-storyforge.111",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_111_to_112_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.111",
            "1.4-storyforge.112",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "standalone-wands-wizards",
            "storyforge.wands-wizards",
            "1.4-storyforge.110",
            "1.4-storyforge.112",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_112_to_113_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.112",
            "1.4-storyforge.113",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.111",
            "1.4-storyforge.113",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.112",
            "1.4-storyforge.113",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_113_to_114_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.113",
            "1.4-storyforge.114",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.112",
            "1.4-storyforge.114",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.113",
            "1.4-storyforge.114",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_114_to_115_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.114",
            "1.4-storyforge.115",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.113",
            "1.4-storyforge.115",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.114",
            "1.4-storyforge.115",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_115_to_116_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.115",
            "1.4-storyforge.116",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.114",
            "1.4-storyforge.116",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.115",
            "1.4-storyforge.116",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_116_to_117_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.116",
            "1.4-storyforge.117",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.114",
            "1.4-storyforge.117",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.116",
            "1.4-storyforge.117",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_117_to_118_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.117",
            "1.4-storyforge.118",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.117",
            "1.4-storyforge.118",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_119_to_120_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.119",
            "1.4-storyforge.120",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.119",
            "1.4-storyforge.120",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_122_to_123_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.122",
            "1.4-storyforge.123",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.122",
            "1.4-storyforge.123",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_123_to_124_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.123",
            "1.4-storyforge.124",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.123",
            "1.4-storyforge.124",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_124_to_125_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.124",
            "1.4-storyforge.125",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.124",
            "1.4-storyforge.125",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_125_to_126_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.125",
            "1.4-storyforge.126",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.124",
            "1.4-storyforge.126",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.125",
            "1.4-storyforge.126",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_126_to_127_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.126",
            "1.4-storyforge.127",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.125",
            "1.4-storyforge.127",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.126",
            "1.4-storyforge.127",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_127_to_128_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.127",
            "1.4-storyforge.128",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.126",
            "1.4-storyforge.128",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.127",
            "1.4-storyforge.128",
        ));
    }

    #[test]
    fn standalone_wands_wizards_version_128_to_129_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.128",
            "1.4-storyforge.129",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.127",
            "1.4-storyforge.129",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.128",
            "1.4-storyforge.129",
        ));
    }

    #[test]
    fn academy_120_muggle_dueling_release_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(10);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "afe03869f0edfedaeb0b2d4b1de94174d936955d56e6d5b5e867e6af77f44200",
        );
        previous.ruleset_version = "1.4-storyforge.120".to_owned();
        previous.ruleset_fingerprint =
            "f1001d7afca80a4d1359791e539d495487f9c499ff9780ddefa975629d788255".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.120",
            "1.4-storyforge.121",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.120",
            "1.4-storyforge.121",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.120",
            "1.4-storyforge.121",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(
            previous.payload.game.character.as_ref().unwrap().classes,
            before.character.as_ref().unwrap().classes
        );
        assert_eq!(
            previous.payload.game.character.as_ref().unwrap().selections,
            before.character.as_ref().unwrap().selections
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_129_depulso_contest_release_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368",
        );
        previous.ruleset_version = "1.4-storyforge.128".to_owned();
        previous.ruleset_fingerprint =
            "1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.128",
            "1.4-storyforge.129",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.128",
            "1.4-storyforge.129",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.128",
            "1.4-storyforge.129",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_130_intus_sunt_release_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee",
        );
        previous.ruleset_version = "1.4-storyforge.129".to_owned();
        previous.ruleset_fingerprint =
            "b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.129",
            "1.4-storyforge.130",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.129",
            "1.4-storyforge.130",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.129",
            "1.4-storyforge.130",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_131_veela_choice_release_accepts_only_the_exact_130_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "89e73cf5f7b4324a4a55463eb62e909144fb7e941fac8113998d4281befe739a",
        );
        previous.ruleset_version = "1.4-storyforge.130".to_owned();
        previous.ruleset_fingerprint =
            "46b8dc826ac8fb8964abfc8547b772abffe42043bc07c9151a89e1654b0c8361".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.130",
            "1.4-storyforge.131",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.130",
            "1.4-storyforge.131",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.130",
            "1.4-storyforge.131",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_134_slugulus_release_accepts_only_the_exact_133_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413",
        );
        previous.ruleset_version = "1.4-storyforge.133".to_owned();
        previous.ruleset_fingerprint =
            "02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.133",
            "1.4-storyforge.134",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.133",
            "1.4-storyforge.134",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.133",
            "1.4-storyforge.134",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_133_cantis_release_accepts_only_the_exact_132_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7",
        );
        previous.ruleset_version = "1.4-storyforge.132".to_owned();
        previous.ruleset_fingerprint =
            "6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.132",
            "1.4-storyforge.133",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.132",
            "1.4-storyforge.133",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.132",
            "1.4-storyforge.133",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_132_veela_charm_release_accepts_only_the_exact_131_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "a7918be3bdb1d2245250d4b258822a7cb3df3907da73889cd2457ea07df7c339",
        );
        previous.ruleset_version = "1.4-storyforge.131".to_owned();
        previous.ruleset_fingerprint =
            "95d00eadcc6c5d18040d6bb92dee8a17b9cc137223637551819449d14d57a8a9".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.131",
            "1.4-storyforge.132",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.131",
            "1.4-storyforge.132",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.131",
            "1.4-storyforge.132",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_121_muggle_dueling_check_release_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(10);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c",
        );
        previous.ruleset_version = "1.4-storyforge.121".to_owned();
        previous.ruleset_fingerprint =
            "9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.121",
            "1.4-storyforge.122",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.121",
            "1.4-storyforge.122",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.121",
            "1.4-storyforge.122",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(
            previous.payload.game.character.as_ref().unwrap().classes,
            before.character.as_ref().unwrap().classes
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_122_grapple_release_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c",
        );
        previous.ruleset_version = "1.4-storyforge.122".to_owned();
        previous.ruleset_fingerprint =
            "9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.122",
            "1.4-storyforge.124",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.122",
            "1.4-storyforge.124",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.122",
            "1.4-storyforge.124",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(
            previous.payload.game.character.as_ref().unwrap().classes,
            before.character.as_ref().unwrap().classes
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_123_expelliarmus_release_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297",
        );
        previous.ruleset_version = "1.4-storyforge.123".to_owned();
        previous.ruleset_fingerprint =
            "1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.123",
            "1.4-storyforge.124",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.123",
            "1.4-storyforge.124",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.123",
            "1.4-storyforge.124",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.combat, before.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_127_capto_release_migrates_only_exact_prior_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3",
        );
        previous.ruleset_version = "1.4-storyforge.127".to_owned();
        previous.ruleset_fingerprint =
            "925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.127",
            "1.4-storyforge.128",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.127",
            "1.4-storyforge.128",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.127",
            "1.4-storyforge.128",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.combat, before.combat);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_136_exhaustion_pack_upgrade_migrates_only_exact_prior_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "0f4d0ada6b49e5d607c6879a19c602999178cc452068fa8247c90b37d862bb4c",
        );
        previous.ruleset_version = "1.4-storyforge.136".to_owned();
        previous.ruleset_fingerprint =
            "8a8b47b9d75171ce6141a54777b26eb4d52fb26d7b264912ee92331618349562".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.136",
            "1.4-storyforge.137",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.136",
            "1.4-storyforge.137",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.136",
            "1.4-storyforge.137",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_138_immobulus_release_migrates_only_exact_prior_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "1eee975ea6847fb4ae932a2affda18f4752adc7b4223997fa8167b273798224d",
        );
        previous.ruleset_version = "1.4-storyforge.137".to_owned();
        previous.ruleset_fingerprint =
            "621df74abf2c5e455b179b2ce9e450eb01c8d7e994f08de71a9117564e9be118".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.137",
            "1.4-storyforge.138",
        ));

        let mut immediate_previous = previous.clone();
        immediate_previous.ruleset_version = "1.4-storyforge.138".to_owned();
        immediate_previous.ruleset_fingerprint =
            "af00eb8cb3f189b6871594ed8a010144fa8fe65a99b65ce6a9c27d40f24f2b52".to_owned();
        immediate_previous.content_fingerprint =
            "712e22c1a8c8fc9361a2914b4f1744901dc6c090f130935d87887cf4228606d5".to_owned();
        assert!(super::is_compatible_academy_release(
            &immediate_previous,
            "1.4-storyforge.138",
            "1.4-storyforge.139",
        ));
        let mut mismatched_immediate = immediate_previous;
        mismatched_immediate.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched_immediate,
            "1.4-storyforge.138",
            "1.4-storyforge.139",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.137",
            "1.4-storyforge.138",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.137",
            "1.4-storyforge.138",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_135_langlock_patch_migrates_only_exact_prior_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "ad52409f40a3c8209d061e7c4aaad4908163facdd3230b4d558caedb2cc62080",
        );
        previous.ruleset_version = "1.4-storyforge.135".to_owned();
        previous.ruleset_fingerprint =
            "fa52bc21d2250da17912a9167af27f84dd1490cb64bb29697fb723a1d322c7e4".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.135",
            "1.4-storyforge.136",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.135",
            "1.4-storyforge.136",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.135",
            "1.4-storyforge.136",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_134_mimblewimble_release_accepts_only_exact_prior_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682",
        );
        previous.ruleset_version = "1.4-storyforge.134".to_owned();
        previous.ruleset_fingerprint =
            "b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.134",
            "1.4-storyforge.135",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.134",
            "1.4-storyforge.135",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.134",
            "1.4-storyforge.135",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.character, before.character);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn standalone_wands_wizards_121_to_122_patch_is_save_compatible() {
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.121",
            "1.4-storyforge.122",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "academy-demo",
            "storyforge.wands-wizards",
            "1.4-storyforge.121",
            "1.4-storyforge.122",
        ));
        assert!(super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.132",
            "1.4-storyforge.133",
        ));
        assert!(!super::is_compatible_wands_wizards_patch(
            "custom-campaign",
            "storyforge.wands-wizards",
            "1.4-storyforge.132",
            "1.4-storyforge.134",
        ));
    }

    #[test]
    fn academy_125_spell_description_patch_migrates_with_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac",
        );
        previous.ruleset_version = "1.4-storyforge.125".to_owned();
        previous.ruleset_fingerprint =
            "adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.125",
            "1.4-storyforge.126",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push(char::from(48));
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.125",
            "1.4-storyforge.126",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push(char::from(48));
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.125",
            "1.4-storyforge.126",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game, before);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_124_shared_spell_grant_patch_migrates_without_state_changes() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698",
        );
        previous.ruleset_version = "1.4-storyforge.124".to_owned();
        previous.ruleset_fingerprint =
            "1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.124",
            "1.4-storyforge.125",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.124",
            "1.4-storyforge.125",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.124",
            "1.4-storyforge.125",
        ));

        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };
        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);
        assert_eq!(previous.payload.game.combat, before.combat);
        assert_eq!(
            previous.payload.game.character.as_ref().unwrap().classes,
            before.character.as_ref().unwrap().classes
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_119_protego_ward_upgrade_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5",
        );
        previous.ruleset_version = "1.4-storyforge.119".to_owned();
        previous.ruleset_fingerprint =
            "5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.119",
            "1.4-storyforge.120",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.119",
            "1.4-storyforge.120",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.119",
            "1.4-storyforge.120",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_118_blindness_visibility_upgrade_requires_exact_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1",
        );
        previous.ruleset_version = "1.4-storyforge.118".to_owned();
        previous.ruleset_fingerprint =
            "c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.118",
            "1.4-storyforge.119",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.118",
            "1.4-storyforge.119",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.118",
            "1.4-storyforge.119",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn standalone_spell_deflection_patch_backfills_level_three_willpower_saves() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
        let ruleset = storyforge_content::load_ruleset(&root).unwrap();
        let class_id = ContentId::new("ww.casting.willpower").unwrap();
        let mut character = CharacterAggregate::new(
            ruleset.manifest.id.clone(),
            "previous-ruleset-fingerprint".to_owned(),
        );
        character.classes.push(storyforge_core::ClassLevel {
            class_id,
            level: 3,
            hit_die: 10,
        });
        let mut game = GameState::new(ContentId::new("test.scene.start").unwrap());
        game.character = Some(character);
        let mut previous = save_envelope(game, "previous-content-fingerprint");
        previous.campaign_id = "standalone-wands-wizards".to_owned();
        previous.ruleset_version = "1.4-storyforge.114".to_owned();
        previous.ruleset_fingerprint = "previous-ruleset-fingerprint".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: "standalone-wands-wizards",
            content_fingerprint: "current-content-fingerprint",
            ruleset_id: ruleset.manifest.id.as_str(),
            ruleset_version: &ruleset.manifest.version,
            ruleset_fingerprint: &ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));

        let character = previous.payload.game.character.unwrap();
        let feature = ContentId::new("ww.feature.willpower.spell-deflection").unwrap();
        assert!(character.features.contains(&feature));
        assert_eq!(previous.ruleset_version, ruleset.manifest.version);
    }

    #[test]
    fn academy_105_dark_traces_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44",
        );
        previous.ruleset_version = "1.4-storyforge.105".to_owned();
        previous.ruleset_fingerprint =
            "9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.105",
            "1.4-storyforge.106",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.105",
            "1.4-storyforge.106",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.105",
            "1.4-storyforge.106",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_106_survivalist_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896",
        );
        previous.ruleset_version = "1.4-storyforge.106".to_owned();
        previous.ruleset_fingerprint =
            "8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.106",
            "1.4-storyforge.107",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.106",
            "1.4-storyforge.107",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.106",
            "1.4-storyforge.107",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_107_caretaker_upgrade_preserves_and_resumes_character() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let before = app.engine.state().clone();
        let mut previous = save_envelope(
            before.clone(),
            "5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b",
        );
        previous.ruleset_version = "1.4-storyforge.107".to_owned();
        previous.ruleset_fingerprint =
            "d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.107",
            "1.4-storyforge.108",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.107",
            "1.4-storyforge.108",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.107",
            "1.4-storyforge.108",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.expect("compatible save is loaded");
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.character, before.character);

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.character,
            before.character
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_keyboard_releases_orbis_and_hides_sustained_actions() {
        let (mut app, save_dir) = level_up_fixture(3);
        let campaign = app.campaign.as_ref().unwrap();
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        let mut state = app.engine.state().clone();
        let mut combat = CombatState::from_setup(setup);
        combat.conditions.push(storyforge_core::CombatCondition {
            target: storyforge_core::CombatTarget::Enemy,
            condition: ContentId::new("ww.condition.orbis").unwrap(),
            source_spell: Some(ContentId::new("ww.spell.orbis").unwrap()),
            source_spell_level: Some(2),
            rounds_remaining: 5,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: Some(storyforge_core::SustainedCast { level: 2, dc: 13 }),
        });
        state.combat = Some(combat);
        state.selected_choice = 3;
        app.engine = super::campaign_engine(state, campaign).unwrap();
        app.screen = Screen::Story;
        app.focus = Focus::Actions;

        assert_eq!(
            app.engine.sustained_spell_action_title(),
            Some("Crush with Orbis")
        );
        app.update(crate::action::UiAction::MoveDown);
        assert_eq!(
            app.combat_actions()[app.engine.state().selected_choice],
            storyforge_core::CombatAction::UseSustainedSpell
        );
        app.update(crate::action::UiAction::MoveDown);
        assert_eq!(
            app.combat_actions()[app.engine.state().selected_choice],
            storyforge_core::CombatAction::ReleaseConcentration
        );
        app.update(crate::action::UiAction::Confirm);
        assert!(
            !app.combat_actions()
                .contains(&storyforge_core::CombatAction::UseSustainedSpell)
        );
        assert!(
            !app.combat_actions()
                .contains(&storyforge_core::CombatAction::ReleaseConcentration)
        );
        assert_eq!(app.engine.state().combat.as_ref().unwrap().round, 1);
        assert!(
            app.engine
                .state()
                .event_log
                .iter()
                .any(|event| matches!(event, GameEvent::ConcentrationReleased))
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_menu_offers_grapple_for_a_nearby_supported_opponent() {
        let (mut app, save_dir) = level_up_fixture(3);
        let campaign = app.campaign.as_ref().unwrap();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        setup.enemy_hp = 100;
        setup
            .enemy_ability_check_modifiers
            .insert(ContentId::new("core.ability.strength").unwrap(), 1);
        setup
            .enemy_ability_check_modifiers
            .insert(ContentId::new("core.ability.dexterity").unwrap(), 2);
        setup.enemy_held_objects = vec![
            storyforge_core::HeldDuelObject {
                id: ContentId::new("test.object.practice-wand").unwrap(),
                title: "Practice Wand".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
            storyforge_core::HeldDuelObject {
                id: ContentId::new("test.object.field-guide").unwrap(),
                title: "Field Guide".to_owned(),
                disarm_advantage_expires_after_round: None,
            },
        ];
        let opponent = setup.opponent.as_mut().unwrap();
        opponent.distance_feet = 5;
        opponent.size = Some(storyforge_core::CreatureSize::Large);
        let mut state = app.engine.state().clone();
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(3));
        app.engine = super::campaign_engine(state, campaign).unwrap();
        app.screen = Screen::Story;
        app.focus = Focus::Actions;

        assert!(
            app.combat_actions()
                .contains(&storyforge_core::CombatAction::Grapple)
        );
        assert!(
            app.combat_actions()
                .contains(&storyforge_core::CombatAction::Disarm { object_index: 0 })
        );
        assert!(
            app.combat_actions()
                .contains(&storyforge_core::CombatAction::Disarm { object_index: 1 })
        );

        let mut state = app.engine.state().clone();
        state
            .combat
            .as_mut()
            .unwrap()
            .setup
            .opponent
            .as_mut()
            .unwrap()
            .distance_feet = 10;
        app.engine = super::campaign_engine(state, campaign).unwrap();
        assert!(
            !app.combat_actions()
                .contains(&storyforge_core::CombatAction::Grapple)
        );
        assert!(
            !app.combat_actions()
                .contains(&storyforge_core::CombatAction::Disarm { object_index: 0 })
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_menu_offers_due_protego_dedication_maintenance() {
        let (mut app, save_dir) = level_up_fixture(3);
        let campaign = app.campaign.as_ref().unwrap();
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        let mut state = app.engine.state().clone();
        let mut combat = CombatState::from_setup(setup);
        combat.conditions.push(storyforge_core::CombatCondition {
            target: storyforge_core::CombatTarget::Player,
            condition: ContentId::new("ww.condition.protego").unwrap(),
            source_spell: Some(ContentId::new("ww.spell.protego").unwrap()),
            source_spell_level: Some(1),
            rounds_remaining: 100,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        combat.dedication_upkeep_due = true;
        state.combat = Some(combat);
        state.player_character = Some(crate::headless_character(3));
        state.selected_choice = 4;
        app.engine = super::campaign_engine(state, campaign).unwrap();
        app.screen = Screen::Story;
        app.focus = Focus::Actions;

        assert_eq!(app.engine.dedication_upkeep_title(), Some("Protego"));
        assert_eq!(
            app.combat_actions()[app.engine.state().selected_choice],
            storyforge_core::CombatAction::MaintainDedication
        );
        app.update(crate::action::UiAction::Confirm);
        assert!(app.engine.state().event_log.iter().any(|event| matches!(
            event,
            GameEvent::DedicationMaintained { spells }
                if spells == &[ContentId::new("ww.spell.protego").unwrap()]
        )));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_menu_removes_player_obscuro_with_an_action() {
        let (mut app, save_dir) = level_up_fixture(5);
        let campaign = app.campaign.as_ref().unwrap();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        setup.enemy_hp = 100;
        setup.enemy_attack_bonus = -5;
        setup.enemy_damage.dice = vec![storyforge_core::DiceGroup { count: 1, sides: 1 }];
        setup.enemy_damage.modifier = 0;
        let condition_id = ContentId::new("ww.condition.obscuro").unwrap();
        let conjunctivia_id = ContentId::new("ww.spell.conjunctivia").unwrap();
        let melofors_id = ContentId::new("ww.spell.melofors").unwrap();
        let mut state = app.engine.state().clone();
        state
            .character
            .as_mut()
            .expect("level-up fixture has a character")
            .spellcasting
            .known_spells = vec![conjunctivia_id.clone(), melofors_id.clone()];
        let mut combat = CombatState::from_setup(setup);
        combat.conditions.push(storyforge_core::CombatCondition {
            target: storyforge_core::CombatTarget::Player,
            condition: condition_id.clone(),
            source_spell: Some(ContentId::new("ww.spell.obscuro").unwrap()),
            source_spell_level: Some(1),
            rounds_remaining: 10,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.combat = Some(combat);
        state.player_character = Some(crate::headless_character(5));
        state.selected_choice = 0;
        app.engine = super::campaign_engine(state, campaign).unwrap();
        app.screen = Screen::Story;
        app.focus = Focus::Actions;

        assert!(
            app.spellbook_entries()
                .iter()
                .any(|spell| spell.id == conjunctivia_id)
        );
        assert!(
            app.spellbook_entries()
                .iter()
                .any(|spell| spell.id == melofors_id)
        );
        assert!(app.spellbook_can_target_opponent_at_level(&conjunctivia_id, 3));
        assert!(!app.spellbook_can_target_opponent_at_level(&melofors_id, 3));

        let removal =
            storyforge_core::CombatAction::RemoveActionRemovableCondition { condition_index: 0 };
        let action_index = app
            .combat_actions()
            .iter()
            .position(|action| *action == removal)
            .expect("eligible player condition appears in the duel menu");
        assert_eq!(
            app.engine.player_action_removable_conditions(),
            vec![condition_id.clone()]
        );
        for _ in 0..action_index {
            app.update(crate::action::UiAction::MoveDown);
        }
        assert_eq!(
            app.combat_actions()[app.engine.state().selected_choice],
            removal
        );
        app.update(crate::action::UiAction::Confirm);

        assert!(app.engine.state().event_log.iter().any(|event| matches!(
            event,
            GameEvent::CombatConditionRemovedByAction {
                target: storyforge_core::CombatTarget::Player,
                condition,
                ..
            } if condition == &condition_id
        )));
        assert!(app.engine.state().combat.as_ref().is_none_or(|combat| {
            combat
                .conditions
                .iter()
                .all(|active| active.condition != condition_id)
        }));
        assert!(app.spellbook_can_target_opponent_at_level(&melofors_id, 3));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_keyboard_movement_persists_split_movement_and_separation() {
        let (mut app, save_dir) = level_up_fixture(3);
        let campaign = app.campaign.as_ref().unwrap();
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        let mut state = app.engine.state().clone();
        state.combat = Some(CombatState::from_setup(setup));
        state.selected_choice = 3;
        state.player_character = Some(crate::headless_character(3));
        app.engine = super::campaign_engine(state, campaign).unwrap();
        app.screen = Screen::Story;
        app.focus = Focus::Actions;
        assert!(
            !app.combat_actions()
                .contains(&storyforge_core::CombatAction::UnarmedStrike)
        );
        app.update(crate::action::UiAction::MoveDown);
        assert_eq!(
            app.combat_actions()[app.engine.state().selected_choice],
            storyforge_core::CombatAction::MoveCloser
        );
        app.update(crate::action::UiAction::Confirm);
        let combat = app.engine.state().combat.as_ref().unwrap();
        assert_eq!(combat.round, 1);
        assert_eq!(combat.setup.opponent.unwrap().distance_feet, 5);
        assert!(combat.player_movement_spent_feet > 0);
        assert!(!combat.player_movement_used);
        assert!(app.engine.duel_unarmed_strike_available());
        assert!(
            app.combat_actions()
                .contains(&storyforge_core::CombatAction::UnarmedStrike)
        );
        assert!(
            app.combat_actions()
                .contains(&storyforge_core::CombatAction::MoveAway)
        );
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat.as_ref(), Some(combat));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn duel_menu_offers_stand_up_and_saves_its_movement_cost() {
        let (mut app, save_dir) = level_up_fixture(3);
        let campaign = app.campaign.as_ref().unwrap();
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .unwrap();
        let mut state = app.engine.state().clone();
        let mut combat = CombatState::from_setup(setup);
        combat.conditions.push(storyforge_core::CombatCondition {
            target: storyforge_core::CombatTarget::Player,
            condition: ContentId::new("ww.condition.petrificus-prone").unwrap(),
            source_spell: None,
            source_spell_level: None,
            rounds_remaining: 1,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.combat = Some(combat);
        state.selected_choice = 3;
        state.player_character = Some(crate::headless_character(3));
        app.engine = super::campaign_engine(state, campaign).unwrap();
        app.screen = Screen::Story;
        app.focus = Focus::Actions;

        assert_eq!(app.engine.duel_stand_cost(), Some(15));
        assert!(
            app.combat_actions()
                .contains(&storyforge_core::CombatAction::StandUp)
        );
        for _ in 0..3 {
            app.update(crate::action::UiAction::MoveDown);
        }
        assert_eq!(
            app.combat_actions()[app.engine.state().selected_choice],
            storyforge_core::CombatAction::StandUp
        );
        app.update(crate::action::UiAction::Confirm);

        let combat = app.engine.state().combat.as_ref().unwrap();
        assert!(
            combat
                .conditions
                .iter()
                .all(|condition| condition.condition.as_str() != "ww.condition.petrificus-prone")
        );
        assert_eq!(combat.player_movement_spent_feet, 15);
        assert!(app.engine.state().event_log.iter().any(|event| matches!(
            event,
            GameEvent::CombatStoodUp {
                actor: storyforge_core::CombatActor::Player,
                movement_spent_feet: 15
            }
        )));
        let saved = super::load_save(app.campaign.as_ref().unwrap())
            .unwrap()
            .envelope
            .unwrap();
        assert_eq!(saved.payload.game.combat.as_ref(), Some(combat));
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_saved_orbis_keeps_restraint_on_upgrade_and_resume() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should define a duel setup");
        let mut combat = CombatState::from_setup(setup);
        combat.conditions.push(storyforge_core::CombatCondition {
            condition: ContentId::new("ww.condition.orbis").unwrap(),
            target: storyforge_core::CombatTarget::Enemy,
            source_spell: Some(ContentId::new("ww.spell.orbis").unwrap()),
            source_spell_level: Some(2),
            rounds_remaining: 5,
            ends_on_save: None,
            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        state.combat = Some(combat.clone());
        let path = super::save_path(campaign);
        let current = &campaign.ruleset.manifest.version;
        for (version, rules_fingerprint, pack_fingerprint) in [
            (
                "1.4-storyforge.64",
                "6819f2ed3ac4e6de7d71d0a4fd43d9441486014b81c93bb7c80a4353e0515949",
                "b1bf281ebf5e4fe3cb9123613da94424cdcd68dcee82e6877628d8272a7d9da2",
            ),
            (
                "1.4-storyforge.65",
                "efa71f52c07ba3f13de4be417f07099b7b1ac42345ce446cbffbabcdf8f929ec",
                "8c068a0d67f6bdb64fa0e0b2726470e99c7cc7b3d41de2691c16da9bfb3eb36a",
            ),
            (
                "1.4-storyforge.66",
                "ba24e888f582d09e01708e36bfe9f23221927eafb7f4291b54b456658b2fc011",
                "79f3d61b8e4efb9da7141fab9ff925cffc101486d57ea37b260c533d301e9d72",
            ),
            (
                "1.4-storyforge.67",
                "9475594ec4ef7069ef49eacea41d8d6500a357ccf83cf97c025bf07f8808fe9c",
                "50137964d0a8bd3bdee7a019221c5b48e131bde58199a7495e90d234f9d26358",
            ),
        ] {
            let mut previous = save_envelope(state.clone(), pack_fingerprint);
            previous
                .payload
                .game
                .combat
                .as_mut()
                .unwrap()
                .setup
                .enemy_ability_check_modifiers
                .clear();
            previous
                .payload
                .game
                .combat
                .as_mut()
                .unwrap()
                .setup
                .movement = None;
            previous.ruleset_version = version.to_owned();
            previous.ruleset_fingerprint = rules_fingerprint.to_owned();
            assert!(super::is_compatible_academy_release(
                &previous, version, current
            ));
            fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

            previous.ruleset_fingerprint.push('0');
            assert!(!super::is_compatible_academy_release(
                &previous, version, current
            ));
            let upgraded = super::load_save(campaign).unwrap();
            assert!(upgraded.needs_rewrite);
            let upgraded = upgraded.envelope.unwrap();
            assert_eq!(&upgraded.ruleset_version, current);
            assert_eq!(upgraded.payload.game.combat.as_ref(), Some(&combat));

            fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
            let resumed = super::load_save(campaign).unwrap();
            assert!(!resumed.needs_rewrite);
            assert_eq!(
                resumed.envelope.unwrap().payload.game.combat.as_ref(),
                Some(&combat)
            );
        }
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_version_63_save_migrates_and_resumes_after_orbis_pack_update() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should define a duel setup");
        let opponent = setup.opponent.as_mut().unwrap();
        opponent.size = None;
        opponent.on_ground = None;
        state.combat = Some(CombatState::from_setup(setup));
        let mut previous = save_envelope(
            state,
            "22750a644b59e45391125dc01123748d652f5807c2a2a44d92556df536f81cf1",
        );
        previous.ruleset_version = "1.4-storyforge.63".to_owned();
        previous.ruleset_fingerprint =
            "aa57b041f3f1c37929e9f37c649b3df5214f3ac9fcd506ac3ae366df869da38b".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        let opponent = upgraded
            .payload
            .game
            .combat
            .as_ref()
            .unwrap()
            .setup
            .opponent
            .unwrap();
        assert_eq!(opponent.size, Some(storyforge_core::CreatureSize::Medium));
        assert_eq!(opponent.on_ground, Some(true));
        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();

        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().ruleset_version,
            campaign.ruleset.manifest.version
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spell_pack_upgrade_preserves_a_version_26_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "cfd66ad39f8aedfd99b6bca8ade1e32641ac3c1d01e57cd10ca1114144b8ba91",
        );
        previous.ruleset_version = "1.4-storyforge.26".to_owned();
        previous.ruleset_fingerprint =
            "c2e72ab95fab387cabee7ac1aee75db2a488386233a6873c67a005a249f37f86".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_latest_spell_pack_upgrade_preserves_a_version_27_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "75c49a3c4517719a023009c19e7b8c9285ac4446aa94f1d164ca6815fce5374c",
        );
        previous.ruleset_version = "1.4-storyforge.27".to_owned();
        previous.ruleset_fingerprint =
            "9d540aa00afcba65a61b0af0ab48c7885279cf0be099716e3c45d1967f8128a7".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_latest_spell_pack_upgrade_preserves_a_version_28_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "0829fb68182d2e4f3e687b62bb61c8241c6232f92a5c331635b650ceb7f633a0",
        );
        previous.ruleset_version = "1.4-storyforge.28".to_owned();
        previous.ruleset_fingerprint =
            "4903c07b3dc49bb38abc1152e094a7e99efd7f46b5dfd98ab948c4497e3b9732".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_short_rest_recovery_pack_upgrade_preserves_a_version_29_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "9abad1c283c74acd6b235f1a9de5d1e5b8457a24159ac292a768c18689af0b10",
        );
        previous.ruleset_version = "1.4-storyforge.29".to_owned();
        previous.ruleset_fingerprint =
            "8fe60c913d5e6eb5ba06f73d05ac916989a5a56f077baed3bfc30301fe8fb871".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_bombarda_pack_upgrade_preserves_a_version_30_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "0b2ba797bc84bd930708d4b1fc0b396fc0e54077a35c202347ea46967b4160bb",
        );
        previous.ruleset_version = "1.4-storyforge.30".to_owned();
        previous.ruleset_fingerprint =
            "81748828f3838d9e59419915dccc20c6bfba2d479dfebbbfcd873aacdc05346e".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_brackium_emendo_pack_upgrade_preserves_a_version_32_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "b341622698b0914b13f8dad4be906d79814ada61647cd19d1d7bd7a416691f85",
        );
        previous.ruleset_version = "1.4-storyforge.32".to_owned();
        previous.ruleset_fingerprint =
            "ff50808dec20469facad01dd33723ee3bf93f0b7b5ebf50030f623c510cb75de".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_devicto_pack_upgrade_preserves_a_version_33_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "6711243af12d30794dc7b769b8b1b371bec95da18f3781facc5d9679db88e15e",
        );
        previous.ruleset_version = "1.4-storyforge.33".to_owned();
        previous.ruleset_fingerprint =
            "52efbb421bb194125af836e49a46b47f4bf4665fabd3d4c0d2fdbbd1adb0f88d".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_densaugeo_pack_upgrade_preserves_a_version_34_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "00b39500c4aa77c71cd174a372ebf4ce2c77467e606b7dad4b33bb6b899f2506",
        );
        previous.ruleset_version = "1.4-storyforge.34".to_owned();
        previous.ruleset_fingerprint =
            "d9700e3f6711a90c0ec250307fcee1f3c0501f32f18726d003f8067d4e3b2ab7".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_wands_wizards_patch_upgrade_backfills_rain_wraith_saving_throws() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut setup = campaign
            .scenes
            .iter()
            .flat_map(|scene| &scene.choices)
            .find_map(|choice| choice.combat.clone())
            .expect("the Academy should define a duel setup");
        assert_eq!(setup.encounter_id.as_str(), "academy.encounter.rain-wraith");
        setup.enemy_saving_throw_modifiers.clear();
        state.combat = Some(CombatState::from_setup(setup));
        let mut previous = save_envelope(
            state,
            "093977f7935da559638ca8c7835563216d74303937d546f946fa1684b7dd1d8d",
        );
        previous.ruleset_version = "1.4-storyforge.37".to_owned();
        previous.ruleset_fingerprint =
            "bfac48c6404793a289e8d6bdd3c4c46d3c8874a6c7db4af72313e84aba538b52".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(
            upgraded
                .payload
                .game
                .combat
                .as_ref()
                .unwrap()
                .setup
                .enemy_saving_throw_modifiers
                .get(&ContentId::new("core.ability.dexterity").unwrap()),
            Some(&2)
        );
        assert_eq!(
            upgraded
                .payload
                .game
                .combat
                .as_ref()
                .unwrap()
                .setup
                .enemy_saving_throw_modifiers
                .get(&ContentId::new("core.ability.strength").unwrap()),
            Some(&1)
        );
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        let resumed = resumed.envelope.unwrap();
        let modifiers = &resumed
            .payload
            .game
            .combat
            .as_ref()
            .unwrap()
            .setup
            .enemy_saving_throw_modifiers;
        assert_eq!(
            modifiers.get(&ContentId::new("core.ability.dexterity").unwrap()),
            Some(&2)
        );
        assert_eq!(
            modifiers.get(&ContentId::new("core.ability.strength").unwrap()),
            Some(&1)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_deprimo_patch_upgrade_preserves_a_version_38_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "d5746881903beadb801b639007e791fff0b5caba2daa42c6a5c0f35c38d3e68c",
        );
        previous.ruleset_version = "1.4-storyforge.38".to_owned();
        previous.ruleset_fingerprint =
            "d68706f97e15dea27a5d5e08fc3b204a27a1cec64b736e55ebf32cb903399f7a".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_slugulus_patch_upgrade_preserves_a_version_90_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2",
        );
        previous.ruleset_version = "1.4-storyforge.90".to_owned();
        previous.ruleset_fingerprint =
            "c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_slugulus_status_patch_preserves_a_version_91_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 456;
        let mut previous = save_envelope(
            state,
            "974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c",
        );
        previous.ruleset_version = "1.4-storyforge.91".to_owned();
        previous.ruleset_fingerprint =
            "09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.91",
            "1.4-storyforge.92",
        ));

        let mut mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.91",
            "1.4-storyforge.92",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(456));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(456)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_diffindo_size_patch_preserves_a_version_92_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 789;
        let mut previous = save_envelope(
            state,
            "bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22",
        );
        previous.ruleset_version = "1.4-storyforge.92".to_owned();
        previous.ruleset_fingerprint =
            "c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.92",
            "1.4-storyforge.93",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.92",
            "1.4-storyforge.93",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.92",
            "1.4-storyforge.93",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(789));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(789)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_diffindo_counterspell_patch_preserves_a_version_93_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 789;
        let mut previous = save_envelope(
            state,
            "79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874",
        );
        previous.ruleset_version = "1.4-storyforge.93".to_owned();
        previous.ruleset_fingerprint =
            "17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.93",
            "1.4-storyforge.94",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.93",
            "1.4-storyforge.94",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.93",
            "1.4-storyforge.94",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(789));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(789)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_incarcerous_patch_preserves_an_exact_version_94_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 246;
        let mut previous = save_envelope(
            state,
            "357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da",
        );
        previous.ruleset_version = "1.4-storyforge.94".to_owned();
        previous.ruleset_fingerprint =
            "b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.94",
            "1.4-storyforge.95",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.94",
            "1.4-storyforge.95",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.94",
            "1.4-storyforge.95",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(246));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(246)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_tarantallegra_patch_preserves_an_exact_version_95_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 246;
        let mut previous = save_envelope(
            state,
            "bbda273cad60dc1e855accac894310a3e0d0ca15d4ca3d9c6a65b6cb50496985",
        );
        previous.ruleset_version = "1.4-storyforge.95".to_owned();
        previous.ruleset_fingerprint =
            "d3f1880dac36be0f3633b089eb5acf06a24a830e20222943c1a195ba3aa923ff".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.95",
            "1.4-storyforge.96",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.95",
            "1.4-storyforge.96",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.95",
            "1.4-storyforge.96",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(246));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(246)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_infirma_cerebra_patch_preserves_an_exact_version_97_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 398;
        let mut previous = save_envelope(
            state,
            "cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193",
        );
        previous.ruleset_version = "1.4-storyforge.97".to_owned();
        previous.ruleset_fingerprint =
            "a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.97",
            "1.4-storyforge.98",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.97",
            "1.4-storyforge.98",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.97",
            "1.4-storyforge.98",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(398));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(398)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_obscuro_patch_preserves_an_exact_version_98_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 499;
        let mut previous = save_envelope(
            state,
            "c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f",
        );
        previous.ruleset_version = "1.4-storyforge.98".to_owned();
        previous.ruleset_fingerprint =
            "6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.98",
            "1.4-storyforge.99",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.98",
            "1.4-storyforge.99",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.98",
            "1.4-storyforge.99",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(499));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(499)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_colloshoo_patch_preserves_an_exact_version_99_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 499;
        let mut previous = save_envelope(
            state,
            "4b1a64cc3eed6d82d4acdc552242eebcb0cd5e1ae8c8edbd69ccf53de7dd9ea7",
        );
        previous.ruleset_version = "1.4-storyforge.99".to_owned();
        previous.ruleset_fingerprint =
            "56f58aa6b1e9c62ad213b515254c39daf4901d70dfa80479bf75a77374f57301".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.99",
            "1.4-storyforge.100",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.99",
            "1.4-storyforge.100",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.99",
            "1.4-storyforge.100",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(499));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(499)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_impedimenta_patch_preserves_an_exact_version_96_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 357;
        let mut previous = save_envelope(
            state,
            "7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd",
        );
        previous.ruleset_version = "1.4-storyforge.96".to_owned();
        previous.ruleset_fingerprint =
            "6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94".to_owned();
        assert!(super::is_compatible_academy_release(
            &previous,
            "1.4-storyforge.96",
            "1.4-storyforge.97",
        ));

        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.96",
            "1.4-storyforge.97",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.96",
            "1.4-storyforge.97",
        ));

        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();
        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(357));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(357)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_prone_rules_upgrade_preserves_a_version_88_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33",
        );
        previous.ruleset_version = "1.4-storyforge.88".to_owned();
        previous.ruleset_fingerprint =
            "d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_prone_description_patch_preserves_a_version_89_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6",
        );
        previous.ruleset_version = "1.4-storyforge.89".to_owned();
        previous.ruleset_fingerprint =
            "708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_conjunctivia_patch_upgrade_preserves_a_version_39_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 123;
        let mut previous = save_envelope(
            state,
            "b27778eb9b12856fb14d3f22450577da8f2bc16535d587c476a3c2e582b4bf8c",
        );
        previous.ruleset_version = "1.4-storyforge.39".to_owned();
        previous.ruleset_fingerprint =
            "c080cbfe4418f366276516928632971c6fc46aaa37c79c8f71db21010ea48ac2".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(123));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(123)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_sagittario_patch_upgrade_preserves_a_version_40_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 456;
        let mut previous = save_envelope(
            state,
            "f34af9ecfcc97df442f662f947e5895af0b4befb7d2d90cb339cc6480f4239e6",
        );
        previous.ruleset_version = "1.4-storyforge.40".to_owned();
        previous.ruleset_fingerprint =
            "f9f71e16fc547656b316a8f7f5b9de57cf569f95da5c301c3596693458fc2fd3".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(456));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(456)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_petrificus_patch_upgrade_preserves_a_version_41_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 789;
        let mut previous = save_envelope(
            state,
            "c897d4f828e051d4f442b50adf28244df8e4e73e9df0694f1c42423f6561e240",
        );
        previous.ruleset_version = "1.4-storyforge.41".to_owned();
        previous.ruleset_fingerprint =
            "0012299836291da88a318c01732d2f0303d72c92bbd6d0591024c2415aa5fdf8".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(789));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(789)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_reparifors_release_upgrades_a_version_42_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 912;
        let mut previous = save_envelope(
            state,
            "4309794f36438c7ada0b4c54612e52a7edecfa6146eb622430fce3aeec365b84",
        );
        previous.ruleset_version = "1.4-storyforge.42".to_owned();
        previous.ruleset_fingerprint =
            "0bb4ecb203e172e5e46ea3fc306b2a628c9ca92bbd49c4393315c891214610d0".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(912));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(912)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_reparifors_summary_patch_upgrades_a_version_44_save() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.character.as_mut().unwrap().experience = 945;
        let mut previous = save_envelope(
            state,
            "4b9a97e3c394441060e96c7f4ec5791db7b25171fc1c90ffeabeb00d48837940",
        );
        previous.ruleset_version = "1.4-storyforge.44".to_owned();
        previous.ruleset_fingerprint =
            "f64d89a95f90d28b78deb7781b44498672da1315d2be6cf6b19c83803c7c2593".to_owned();
        let path = super::save_path(campaign);
        fs::write(&path, ron::ser::to_string(&previous).unwrap()).unwrap();

        let upgraded = super::load_save(campaign).unwrap();
        assert!(upgraded.needs_rewrite);
        let upgraded = upgraded.envelope.unwrap();
        assert_eq!(upgraded.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(upgraded.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
        assert_eq!(upgraded.payload.game.total_experience(), Some(945));

        fs::write(&path, ron::ser::to_string(&upgraded).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(
            resumed.envelope.unwrap().payload.game.total_experience(),
            Some(945)
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_release_46_save_migrates_from_its_published_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "cd4937ea27fb38fb0ea85a83eb9edc286193803f23adf77a211aa40fc933613a",
        );
        previous.ruleset_version = "1.4-storyforge.46".to_owned();
        previous.ruleset_fingerprint =
            "0ed9bea0443da8026662ed543d60cd56f9312be4d9f82056ee7f0a109b5b64fc".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_release_51_save_migrates_from_its_published_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "d1c5178b90e7d1f59f2e302a221f888d21c1d0ab3216304608d2e76a2ddf4f5a",
        );
        previous.ruleset_version = "1.4-storyforge.51".to_owned();
        previous.ruleset_fingerprint =
            "8bab1e27b73d02262c68dd1f3444b06becdd56352670df52da9c2918e40a7b6a".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_release_50_save_migrates_from_its_published_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "4e91b2463667ffab2f37b64d1671c98611044aa2354d9115fed36029463fa94f",
        );
        previous.ruleset_version = "1.4-storyforge.50".to_owned();
        previous.ruleset_fingerprint =
            "632faae48fe45b854998c70349b4656696f64c315233f78502877e87705f682e".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_release_49_save_migrates_from_its_published_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "cbcceef130dc65268dfa559bc90486d784272e40b2b678b7b2c107a276658e80",
        );
        previous.ruleset_version = "1.4-storyforge.49".to_owned();
        previous.ruleset_fingerprint =
            "21a0fb4ae9acbc8a2e323c88f52a48da90dcaeb1daefc1a18ee016347ecefa44".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_release_47_save_migrates_from_its_published_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "9a4e178668596efa39cf40ea95564a1e4f6d51fd616b8f3ec8c036f66bbce6d4",
        );
        previous.ruleset_version = "1.4-storyforge.47".to_owned();
        previous.ruleset_fingerprint =
            "5807fc671ab51ffb7b027b5e0714b8081bff718393e92dada936b4c17e56d8cf".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_release_48_save_migrates_from_its_published_fingerprints() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "7c862f80082d68f1595079332b9bd8f75225b5f52251e9c062d83e491bbaa78c",
        );
        previous.ruleset_version = "1.4-storyforge.48".to_owned();
        previous.ruleset_fingerprint =
            "c0f90d6728d60225d7ba3b7f411cdf566b401554587e52616a94c30c83e3929e".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));
        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        assert_eq!(previous.ruleset_fingerprint, campaign.ruleset.fingerprint);
        assert_eq!(previous.content_fingerprint, campaign.fingerprint);

        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_school_spell_upgrade_backfills_only_missing_bonus_spells() {
        let (app, save_dir) =
            level_up_fixture_for_class(5, "ww.casting.technique", Some("ww.school.healing"));
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        let character = state.character.as_mut().unwrap();
        let anapneo = ContentId::new("ww.spell.anapneo").unwrap();
        let cantrip_index = character
            .spellcasting
            .known_spells
            .iter()
            .position(|known| {
                campaign
                    .ruleset
                    .catalog
                    .spells
                    .iter()
                    .any(|spell| &spell.id == known && spell.level == 0)
            })
            .expect("fixture should know a cantrip");
        character.spellcasting.known_spells[cantrip_index] = anapneo.clone();
        character.spellcasting.slots.insert(
            3,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut previous = save_envelope(
            state,
            "bad2043bf88f1818a5030f925e6cced44631e2e3fb3867e2164feb295d8aba1b",
        );
        previous.ruleset_version = "1.4-storyforge.45".to_owned();
        previous.ruleset_fingerprint =
            "82bf0fca076fc4f8cd64d05de7c4278d0b15e810a2a62df01199992f0312e9e1".to_owned();
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));

        assert_eq!(previous.ruleset_version, campaign.ruleset.manifest.version);
        let character = previous.payload.game.character.unwrap();
        let intus_sunt = ContentId::new("ww.spell.intus-sunt").unwrap();
        assert!(character.spellcasting.known_spells.contains(&anapneo));
        assert!(!character.spellcasting.bonus_spells.contains(&anapneo));
        assert!(character.spellcasting.known_spells.contains(&intus_sunt));
        assert_eq!(character.spellcasting.bonus_spells, [intus_sunt]);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_spell_deflection_release_backfills_level_three_willpower_feature() {
        let (app, save_dir) = level_up_fixture(3);
        let campaign = app.campaign.as_ref().expect("fixture campaign is loaded");
        let mut previous = save_envelope(
            app.engine.state().clone(),
            "5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da",
        );
        previous.ruleset_version = "1.4-storyforge.117".to_owned();
        previous.ruleset_fingerprint =
            "4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd".to_owned();
        let mut mismatched = previous.clone();
        mismatched.content_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.117",
            "1.4-storyforge.118",
        ));
        mismatched = previous.clone();
        mismatched.ruleset_fingerprint.push('0');
        assert!(!super::is_compatible_academy_release(
            &mismatched,
            "1.4-storyforge.117",
            "1.4-storyforge.118",
        ));
        let compatibility = SaveCompatibility {
            campaign_id: &campaign.manifest.id,
            content_fingerprint: &campaign.fingerprint,
            ruleset_id: campaign.ruleset.manifest.id.as_str(),
            ruleset_version: &campaign.ruleset.manifest.version,
            ruleset_fingerprint: &campaign.ruleset.fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: Some(&campaign.ruleset.catalog),
        };

        assert!(super::migrate_published_save_if_needed(
            &mut previous,
            compatibility
        ));

        let character = previous.payload.game.character.unwrap();
        let feature = ContentId::new("ww.feature.willpower.spell-deflection").unwrap();
        assert!(character.features.contains(&feature));
        assert_eq!(
            character.provenance[feature.as_str()],
            vec![ContentId::new("ww.casting.willpower").unwrap()]
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn srd_xp_upgrade_requires_unchanged_campaign_files() {
        let (mut app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_mut().unwrap();
        for name in ["dnd-5e-2014-srd", "dnd-5e-2024-srd"] {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../rulesets")
                .join(name);
            campaign.ruleset = storyforge_content::load_ruleset(&root).unwrap();
            campaign.fingerprint = campaign.fingerprint_with_ruleset(&campaign.ruleset.fingerprint);
            let current_id = &campaign.ruleset.manifest.id;
            let previous_fingerprints =
                super::previous_srd_fingerprints(current_id.as_str(), &campaign.ruleset)
                    .expect("the current SRD packs should list exact predecessors");
            assert_eq!(previous_fingerprints.len(), 4);
            for (previous_version, previous_ruleset) in previous_fingerprints {
                let previous_campaign = campaign.fingerprint_with_ruleset(previous_ruleset);
                let mut state = GameState::new(campaign.manifest.entry_scene.clone());
                let mut character =
                    CharacterAggregate::new(current_id.clone(), (*previous_ruleset).to_owned());
                character.experience = 123;
                state.character = Some(character);
                let mut envelope = save_envelope(state, &previous_campaign);
                envelope.ruleset_id = current_id.to_string();
                envelope.ruleset_version = (*previous_version).to_owned();
                envelope.ruleset_fingerprint = (*previous_ruleset).to_owned();
                let path = super::save_path(campaign);
                fs::write(&path, ron::ser::to_string(&envelope).unwrap()).unwrap();

                let upgraded = super::load_save(campaign).unwrap();
                assert!(upgraded.needs_rewrite);
                let upgraded = upgraded.envelope.unwrap();
                assert_eq!(upgraded.content_fingerprint, campaign.fingerprint);
                let character = upgraded.payload.game.character.unwrap();
                assert_eq!(character.experience, 123);
                assert_eq!(character.ruleset_fingerprint, campaign.ruleset.fingerprint);

                envelope.content_fingerprint = "different-campaign-files".to_owned();
                fs::write(&path, ron::ser::to_string(&envelope).unwrap()).unwrap();
                assert!(super::load_save(campaign).unwrap().envelope.is_none());
                assert!(path.is_file());
            }
        }
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn academy_consumable_upgrade_keeps_an_owned_tonic_and_market_state() {
        let (app, save_dir) = level_up_fixture(1);
        let campaign = app.campaign.as_ref().unwrap();
        let mut earlier = app.engine.state().clone();
        earlier.money = Money::new(4).unwrap();
        let rules = campaign.ruleset.inventory_rules().unwrap();
        let tonic = earlier
            .inventory
            .add_unique_item(
                ContentId::new("academy.item.mending-tonic").unwrap(),
                None,
                ItemQuality::Standard,
                None,
                &rules,
            )
            .unwrap();
        for (version, ruleset_fingerprint, content_fingerprint) in [
            (
                "1.4-storyforge.22",
                "fe60217dd1a0d900012f1503451a452229d6dd8c20cbdbd9c8d2a3a4b5fd1183",
                "e56f939b29163d43cc508922f847c078f8fb80c080c0838ae874192b44dcb3d0",
            ),
            (
                "1.4-storyforge.23",
                "69d4998751cc065818dc85ca8721c3b6b7d9df1ae4b517890ea7e3865688a504",
                "42cd7f56e88a5e3f34972fd07fffbc687e7f941671884dbcdbeadc081f5103da",
            ),
            (
                "1.4-storyforge.25",
                "13f72fb055bdf02e97bf17efc666782c6e4cd325d64ea10d2f3b305a5fc0b8e4",
                "4ef3674a1b6d295f868b5737f6980585214cc685be214b7de42feff02285a435",
            ),
        ] {
            let mut old = save_envelope(earlier.clone(), content_fingerprint);
            old.ruleset_version = version.to_owned();
            old.ruleset_fingerprint = ruleset_fingerprint.to_owned();
            fs::write(
                super::save_path(campaign),
                ron::ser::to_string(&old).unwrap(),
            )
            .unwrap();
            let upgraded = super::load_save(campaign).unwrap();
            assert!(upgraded.needs_rewrite);
            let resumed = upgraded.envelope.unwrap().payload.game;
            assert!(resumed.scene_conditions.is_empty());
            assert_eq!(resumed.money, earlier.money);
            assert_eq!(resumed.shops, earlier.shops);
            assert_eq!(
                resumed.inventory.unique_items().get(&tonic),
                earlier.inventory.unique_items().get(&tonic)
            );
        }
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn inventory_screen_opens_and_returns_to_story_without_mutation() {
        let mut app = App {
            screen: Screen::Story,
            ..App::default()
        };
        let before = app.engine.state().clone();

        app.update(crate::action::UiAction::OpenInventory);

        assert_eq!(app.screen, Screen::Inventory);
        assert_eq!(app.focus, Focus::Inventory);
        assert_eq!(app.engine.state(), &before);

        app.update(crate::action::UiAction::Back);

        assert_eq!(app.screen, Screen::Story);
        assert_eq!(app.engine.state(), &before);
    }

    #[test]
    fn shop_screen_opens_and_returns_to_story_without_mutation() {
        let mut app = App {
            screen: Screen::Story,
            ..App::default()
        };
        let before = app.engine.state().clone();

        app.update(crate::action::UiAction::OpenShop);

        assert_eq!(app.screen, Screen::Shop);
        assert_eq!(app.engine.state(), &before);

        app.update(crate::action::UiAction::Back);

        assert_eq!(app.screen, Screen::Story);
        assert_eq!(app.engine.state(), &before);
    }

    #[test]
    fn inventory_screen_lists_and_groups_character_creation_grants() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_new_pack(&pack).expect("demo campaign should load");
        let campaign = app.campaign.as_ref().expect("campaign should be loaded");
        let mut character = CharacterAggregate::new(
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
        );
        let schoolbag = ContentId::new("ww.item.schoolbag").expect("valid item ID");
        let quill = ContentId::new("ww.item.quill").expect("valid item ID");
        character
            .inventory
            .extend([schoolbag.clone(), quill.clone(), quill.clone()]);
        let mut state =
            GameState::new(ContentId::new("academy.scene.arrival").expect("valid scene ID"));
        state.character = Some(character);
        app.engine = campaign_engine(state, campaign).expect("campaign engine should build");

        let entries = app.inventory_entries();

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].definition_id, schoolbag);
        assert_eq!(entries[0].title, "Schoolbag");
        assert_eq!(entries[0].source, super::InventoryEntrySource::StartingKit);
        assert_eq!(entries[1].definition_id, quill);
        assert_eq!(entries[1].title, "Quill");
        assert_eq!(entries[1].quantity, 2);
    }

    #[test]
    fn inventory_screen_uses_root_commands_to_equip_runtime_items() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_new_pack(&pack).expect("demo campaign should load");
        let save_dir = temporary_save_dir();
        let campaign = app.campaign.as_mut().expect("campaign should be loaded");
        campaign.root = save_dir.clone();
        let item = ContentId::new("test.item.inventory-screen-robe").expect("valid item ID");
        let profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Robe),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        campaign.ruleset.catalog.items.push(ItemDefinition {
            id: item.clone(),
            title: "Test Robe".to_owned(),
            kind: ItemKind::Equipment,
            description: "A test robe.".to_owned(),
            tags: std::collections::BTreeSet::new(),
            modifiers: std::collections::BTreeMap::new(),
            use_effects: std::collections::BTreeMap::new(),
            inventory: Some(profile),
            weapon_profile: None,
        });
        let inventory_rules = campaign
            .ruleset
            .inventory_rules()
            .expect("test item inventory profile should load");
        let mut character = CharacterAggregate::new(
            campaign.ruleset.manifest.id.clone(),
            campaign.ruleset.fingerprint.clone(),
        );
        character.identity.name = "Inventory Test".to_owned();
        let mut state =
            GameState::new(ContentId::new("academy.scene.arrival").expect("valid scene ID"));
        state.character = Some(character);
        state.inventory = Inventory::new(1);
        let instance = state
            .inventory
            .add_unique_item(item, None, ItemQuality::Standard, None, &inventory_rules)
            .expect("test robe should fit");
        app.engine = campaign_engine(state, campaign).expect("campaign engine should build");
        app.screen = Screen::Story;

        app.update(crate::action::UiAction::OpenInventory);
        app.update(crate::action::UiAction::Confirm);
        assert!(app.engine.state().equipment.contains_instance(instance));

        app.update(crate::action::UiAction::Confirm);
        assert!(!app.engine.state().equipment.contains_instance(instance));
        fs::remove_dir_all(save_dir).expect("temporary inventory save should be removable");
    }

    #[test]
    fn dice_screen_toggle_preserves_the_current_focus_and_tab() {
        let mut app = App::default();
        app.select_focus(Focus::Quest);
        let selected_tab = app.selected_tab;

        app.update(crate::action::UiAction::ToggleDiceTray);

        assert!(app.dice_tray.open);
        assert_eq!(app.focus, Focus::Quest);
        assert_eq!(app.selected_tab, selected_tab);

        app.update(crate::action::UiAction::ToggleDiceTray);
        assert!(!app.dice_tray.open);
        assert_eq!(app.focus, Focus::Quest);
    }

    #[test]
    fn open_dice_tray_does_not_capture_actions_panel_navigation() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");
        let arrival = ContentId::new("academy.scene.arrival").expect("valid arrival ID");
        app.engine = GameEngine::new(GameState::new(arrival), 42);
        app.screen = Screen::Story;
        app.select_focus(Focus::Actions);
        app.update(crate::action::UiAction::ToggleDiceTray);

        app.update(crate::action::UiAction::MoveDown);

        assert!(app.dice_tray.open);
        assert_eq!(app.focus, Focus::Actions);
        assert_eq!(app.engine.state().selected_choice, 1);
    }

    fn temporary_save_dir() -> PathBuf {
        static NEXT_TEST_SAVE_ID: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("test clock should be after the epoch")
            .as_nanos();
        let sequence = NEXT_TEST_SAVE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("storyforge-save-test-{nonce}-{sequence}"));
        fs::create_dir_all(&path).expect("test save directory should be creatable");
        path
    }

    fn save_envelope(game: GameState, fingerprint: &str) -> SaveEnvelope {
        SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            campaign_id: "academy-demo".to_owned(),
            ruleset_id: "storyforge.wands-wizards".to_owned(),
            ruleset_version: "1.4-storyforge.2".to_owned(),
            ruleset_fingerprint: "ruleset-fingerprint".to_owned(),
            slot: SaveSlot::Autosave,
            content_fingerprint: fingerprint.to_owned(),
            payload: SavePayload {
                creation: CharacterCreationState::new(7),
                game,
                creation_log: Vec::new(),
                dice_log: Vec::new(),
            },
        }
    }

    #[test]
    fn recoverable_save_keeps_the_previous_revision_as_a_backup() {
        let directory = temporary_save_dir();
        let path = directory.join(".storyforge-save.ron");

        recoverable_write(&path, "first").expect("first save should write");
        recoverable_write(&path, "second").expect("second save should write");

        assert_eq!(
            fs::read_to_string(&path).expect("save should exist"),
            "second"
        );
        assert_eq!(
            fs::read_to_string(backup_path(&path)).expect("backup should exist"),
            "first"
        );
        assert!(!temp_path(&path).exists());
        fs::remove_dir_all(directory).expect("test save directory should be removable");
    }

    #[test]
    fn legacy_save_decodes_into_the_versioned_envelope() {
        let text = include_str!("../tests/fixtures/legacy-save-v0.ron");

        let (envelope, migrated) = decode_save(
            text,
            "academy-demo",
            "fixture-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.2",
            "ruleset-fingerprint",
        )
        .expect("legacy save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.campaign_id, "academy-demo");
        assert_eq!(envelope.payload.creation.candidate_seed, 7);
        assert_eq!(envelope.payload.game.inventory, Inventory::default());
        assert_eq!(envelope.payload.game.equipment, Equipment::default());
    }

    #[test]
    fn save_decode_rejects_a_different_campaign_fingerprint() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let text = ron::ser::to_string(&save_envelope(GameState::new(scene), "original"))
            .expect("save should serialize");

        let error = decode_save(
            &text,
            "academy-demo",
            "changed",
            "storyforge.wands-wizards",
            "1.4-storyforge.2",
            "ruleset-fingerprint",
        )
        .expect_err("changed content should reject the save");

        assert!(error.to_string().contains("fingerprint"));
    }

    #[test]
    fn signature_spell_pack_update_restores_missing_uses_in_older_saves() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid scene ID");
        let mut character = CharacterAggregate::new(
            ContentId::new("storyforge.wands-wizards").expect("valid ruleset ID"),
            "old-ruleset-fingerprint".to_owned(),
        );
        character.selections.insert(
            ContentId::new("ww.category.signature_spells").expect("valid category ID"),
            vec![
                ContentId::new("ww.spell.deprimo").expect("valid spell ID"),
                ContentId::new("ww.spell.depulso").expect("valid spell ID"),
            ],
        );
        character.resources.insert(
            ContentId::new("ww.resource.signature-spell-deprimo").expect("valid resource ID"),
            CharacterResource {
                current: 0,
                maximum: 1,
            },
        );
        let mut game = GameState::new(scene);
        game.character = Some(character);
        let mut old = save_envelope(game, "old-campaign-fingerprint");
        old.ruleset_version = "1.4-storyforge.16".to_owned();
        old.ruleset_fingerprint = "old-ruleset-fingerprint".to_owned();
        let text = ron::ser::to_string(&old).expect("old save should serialize");

        let (migrated, changed) = decode_save(
            &text,
            "academy-demo",
            "current-campaign-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.17",
            "current-ruleset-fingerprint",
        )
        .expect("the additive Signature Spell update should migrate");

        assert!(changed);
        assert_eq!(migrated.ruleset_version, "1.4-storyforge.17");
        assert_eq!(migrated.ruleset_fingerprint, "current-ruleset-fingerprint");
        assert_eq!(migrated.content_fingerprint, "current-campaign-fingerprint");
        let resources = &migrated.payload.game.character.as_ref().unwrap().resources;
        assert_eq!(
            resources[&ContentId::new("ww.resource.signature-spell-deprimo").unwrap()],
            CharacterResource {
                current: 0,
                maximum: 1,
            }
        );
        assert_eq!(
            resources[&ContentId::new("ww.resource.signature-spell-depulso").unwrap()],
            CharacterResource {
                current: 1,
                maximum: 1,
            }
        );
    }

    #[test]
    fn academy_market_upgrade_loads_an_existing_save_once() {
        let (mut app, save_dir) = level_up_fixture(1);
        app.initialize_world();
        let campaign = app.campaign.as_ref().unwrap();
        let mut state = app.engine.state().clone();
        state.money = Money::ZERO;
        state.shops.clear();
        state.inventory = Inventory::new(1);
        let kit = ContentId::new("academy.item.brewing-kit").unwrap();
        let rules = campaign.ruleset.inventory_rules().unwrap();
        let owned_kit = state
            .inventory
            .add_unique_item(kit, None, ItemQuality::Standard, None, &rules)
            .unwrap();

        let mut old = save_envelope(
            state,
            "7ec8b23f62cfe7fe0f942913887334f7b406a7dc69651d1b88f9ac164513e3a4",
        );
        old.ruleset_version = "1.4-storyforge.21".to_owned();
        old.ruleset_fingerprint =
            "711873861d2668a9011f9b6ae6476044ba693fc64c97e9bf4e3da631e371166f".to_owned();
        let path = super::save_path(campaign);
        let old_text = ron::ser::to_string(&old).unwrap();
        let unknown = old_text.replace(&old.content_fingerprint, "different-pack-fingerprint");
        fs::write(&path, &unknown).unwrap();
        let rejected = super::load_save(campaign).unwrap();
        assert!(rejected.envelope.is_none());
        assert_eq!(fs::read_to_string(&path).unwrap(), unknown);

        fs::write(&path, old_text).unwrap();
        let loaded = super::load_save(campaign).unwrap();
        assert!(loaded.needs_rewrite);
        let mut current = loaded.envelope.unwrap();
        let game = &mut current.payload.game;
        assert_eq!(game.money.minor_units(), 12);
        assert_eq!(game.inventory.capacity_slots(), 12);
        assert!(game.inventory.unique_items().contains_key(&owned_kit));
        assert_eq!(
            game.character,
            old.payload.game.character.map(|mut character| {
                character
                    .ruleset_fingerprint
                    .clone_from(&campaign.ruleset.fingerprint);
                character
            })
        );
        // Stock can change and the original allowance can be spent before resuming again.
        let water = ContentId::new("academy.item.clean-water").unwrap();
        let shop = ContentId::new("academy.shop.lantern-apothecary").unwrap();
        game.shops
            .get_mut(&shop)
            .unwrap()
            .set_stock(&water, 2)
            .unwrap();
        game.money = Money::ZERO;
        recoverable_write(&path, &ron::ser::to_string(&current).unwrap()).unwrap();
        let resumed = super::load_save(campaign).unwrap();
        assert!(!resumed.needs_rewrite);
        assert_eq!(resumed.envelope.unwrap().payload.game, current.payload.game);
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
    fn previous_academy_pack_save_resumes_with_fixed_hit_point_history() {
        let (app, save_dir) = level_up_fixture(2);
        let campaign = app.campaign.as_ref().unwrap();
        let mut game = app.engine.state().clone();
        let hp = ContentId::new("core.resource.hit_points").unwrap();
        game.character.as_mut().unwrap().resources.insert(
            hp.clone(),
            CharacterResource {
                current: 7,
                maximum: 10,
            },
        );
        let mut previous = save_envelope(game, "old-campaign-fingerprint");
        previous.ruleset_version = "1.4-storyforge.20".to_owned();
        previous.ruleset_fingerprint = "old-ruleset-fingerprint".to_owned();
        let text = ron::ser::to_string(&previous).unwrap();
        let (resumed, migrated) = decode_save(
            &text,
            campaign.manifest.id.as_str(),
            &campaign.fingerprint,
            campaign.ruleset.manifest.id.as_str(),
            "1.4-storyforge.21",
            &campaign.ruleset.fingerprint,
        )
        .unwrap();
        assert!(migrated);
        assert_eq!(resumed.schema_version, SAVE_SCHEMA_VERSION);
        let character = resumed.payload.game.character.as_ref().unwrap();
        assert!(character.hit_point_rolls.is_empty());
        let derived =
            storyforge_core::derive_character(character, &campaign.ruleset.catalog).unwrap();
        assert_eq!(
            derived.resources[&hp],
            CharacterResource {
                current: 7,
                maximum: 16
            }
        );
        if save_dir.exists() {
            fs::remove_dir_all(save_dir).unwrap();
        }
    }

    #[test]
    fn flexible_casting_pack_update_keeps_schema_and_runtime_state() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid scene ID");
        let mut character = CharacterAggregate::new(
            ContentId::new("storyforge.wands-wizards").expect("valid ruleset ID"),
            "old-ruleset-fingerprint".to_owned(),
        );
        character.spellcasting.temporary_slots.insert(2, 1);
        let mut game = GameState::new(scene);
        game.character = Some(character);
        let mut combat = CombatState::from_setup(DuelSetup {
            encounter_id: ContentId::new("test.encounter.flexible-casting")
                .expect("valid encounter ID"),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 4,
            enemy_ac: 12,
            enemy_attack_bonus: 2,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_held_objects: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: Vec::new(),
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            escape_dc: 12,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Tonic".to_owned(),
            opponent: None,
            item_heal: 4,
        });
        combat.bonus_action_used = true;
        game.combat = Some(combat);
        let mut old = save_envelope(game, "old-campaign-fingerprint");
        old.ruleset_version = "1.4-storyforge.17".to_owned();
        old.ruleset_fingerprint = "old-ruleset-fingerprint".to_owned();
        let text = ron::ser::to_string(&old).expect("old save should serialize");

        let (migrated, changed) = decode_save(
            &text,
            "academy-demo",
            "current-campaign-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.18",
            "current-ruleset-fingerprint",
        )
        .expect("the Flexible Casting ruleset update should migrate");

        assert!(changed);
        assert_eq!(migrated.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(migrated.ruleset_version, "1.4-storyforge.18");
        let migrated_game = &migrated.payload.game;
        assert_eq!(
            migrated_game
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .temporary_slots,
            std::collections::BTreeMap::from([(2, 1)])
        );
        assert!(migrated_game.combat.as_ref().unwrap().bonus_action_used);
    }

    #[test]
    fn content_mismatch_should_preserve_the_existing_save() {
        let directory = temporary_save_dir();
        let path = directory.join(".storyforge-save.ron");
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene");
        let mut old = save_envelope(GameState::new(scene), "previous-content-fingerprint");
        old.schema_version = LEGACY_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("save should serialize");
        fs::write(&path, &text).expect("the old save should be written");
        let compatibility = SaveCompatibility {
            campaign_id: "academy-demo",
            content_fingerprint: "current-content-fingerprint",
            ruleset_id: "storyforge.wands-wizards",
            ruleset_version: "1.4-storyforge.2",
            ruleset_fingerprint: "current-ruleset-fingerprint",
            previous_srd_fingerprints: None,
            ruleset_catalog: None,
        };

        let loaded = preserve_incompatible_save(&path, &backup_path(&path), compatibility)
            .expect("the content mismatch should be reported");

        assert!(loaded.envelope.is_none());
        assert!(
            loaded
                .notice
                .as_deref()
                .is_some_and(|notice| notice.contains("left in place"))
        );
        assert_eq!(
            fs::read_to_string(&path).expect("the original save should remain"),
            text
        );
        assert!(!backup_path(&path).exists());
        fs::remove_dir_all(directory).expect("test save directory should be removable");
    }

    #[test]
    fn save_resume_preserves_typed_character_inventory() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene");
        let item = ContentId::new("ww.item.parchment-roll").expect("valid test item");
        let spell = ContentId::new("ww.spell.stupefy").expect("valid test spell");
        let mut game = GameState::new(scene);
        let mut character = CharacterAggregate::new(
            ContentId::new("storyforge.wands-wizards").expect("valid test ruleset"),
            "ruleset-fingerprint".to_owned(),
        );
        character.inventory.push(item.clone());
        character.spellcasting = CharacterSpellcasting {
            known_spells: vec![spell.clone()],
            slots: std::collections::BTreeMap::from([(
                1,
                CharacterResource {
                    current: 1,
                    maximum: 2,
                },
            )]),
            ..CharacterSpellcasting::default()
        };
        game.character = Some(character);
        let text = ron::ser::to_string(&save_envelope(game, "content-fingerprint"))
            .expect("save should serialize");

        let (resumed, migrated) = decode_save(
            &text,
            "academy-demo",
            "content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.2",
            "ruleset-fingerprint",
        )
        .expect("matching save should resume");

        assert!(!migrated);
        let resumed_character = resumed
            .payload
            .game
            .character
            .expect("generic character should survive save resume");
        assert_eq!(resumed_character.inventory, vec![item]);
        assert_eq!(resumed_character.spellcasting.known_spells, vec![spell]);
        assert_eq!(
            resumed_character.spellcasting.slots[&1],
            CharacterResource {
                current: 1,
                maximum: 2,
            }
        );
    }

    #[test]
    fn save_resume_preserves_runtime_inventory_and_equipment() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let potion = ContentId::new("item.potion").expect("valid item ID");
        let wand = ContentId::new("item.wand").expect("valid item ID");
        let mut rules = InventoryRules::with_attunement_limit(Some(1))
            .expect("positive attunement limit is valid");
        rules
            .insert(
                potion.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: Some(10),
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("valid potion rules");
        rules
            .insert(
                wand.clone(),
                InventoryItemRules {
                    slot_cost: 1,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: Some(EquipmentSlot::Wand),
                    equipment_requirements: Vec::new(),
                    requires_attunement: true,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("valid wand rules");
        let mut game = GameState::new(scene);
        game.inventory = Inventory::new(8);
        game.money = Money::new(35).expect("balance is non-negative");
        let claimed_container =
            ContentId::new("academy.loot.container.test").expect("valid loot container ID");
        game.claimed_loot_containers
            .insert(claimed_container.clone());
        game.inventory
            .add_stack(potion, 2, &rules)
            .expect("potions should fit");
        let potion_id = ContentId::new("item.potion").expect("valid item ID");
        let mut shop = Shop::new(ContentId::new("academy.shop.apothecary").unwrap());
        shop.define_product(
            potion_id,
            4,
            Money::new(7).expect("price is non-negative"),
            PriceModifiers::default(),
        )
        .expect("shop product should be valid");
        game.shops.insert(shop.id().clone(), shop);
        let wand_instance = game
            .inventory
            .add_unique_item(wand, None, ItemQuality::Standard, None, &rules)
            .expect("wand should fit");
        game.equipment
            .attune(&game.inventory, wand_instance, &rules, None)
            .expect("wand should attune");
        game.equipment
            .equip(&game.inventory, wand_instance, &rules)
            .expect("owned wand should equip");
        let expected_inventory = game.inventory.clone();
        let expected_equipment = game.equipment.clone();
        let expected_money = game.money;
        let expected_shops = game.shops.clone();
        let text = ron::ser::to_string(&save_envelope(game, "content-fingerprint"))
            .expect("save should serialize");

        let (resumed, migrated) = decode_save(
            &text,
            "academy-demo",
            "content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("matching save should resume");

        assert!(!migrated);
        assert_eq!(resumed.payload.game.inventory, expected_inventory);
        assert_eq!(resumed.payload.game.equipment, expected_equipment);
        assert_eq!(resumed.payload.game.money, expected_money);
        assert_eq!(resumed.payload.game.shops, expected_shops);
        assert!(
            resumed
                .payload
                .game
                .claimed_loot_containers
                .contains(&claimed_container)
        );
        assert!(
            resumed
                .payload
                .game
                .equipment
                .attuned_items()
                .contains(&wand_instance)
        );
    }

    #[test]
    fn previous_versioned_save_migrates_ruleset_metadata() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "old-campaign-fingerprint");
        old.schema_version = LEGACY_VERSIONED_SAVE_SCHEMA_VERSION;
        old.ruleset_id.clear();
        old.ruleset_version.clear();
        old.ruleset_fingerprint.clear();
        let text = ron::ser::to_string(&old).expect("old save should serialize");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "current-campaign-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.2",
            "current-ruleset-fingerprint",
        )
        .expect("previous versioned save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.ruleset_id, "storyforge.wands-wizards");
        assert_eq!(envelope.ruleset_fingerprint, "current-ruleset-fingerprint");
        assert_eq!(envelope.content_fingerprint, "current-campaign-fingerprint");
    }

    #[test]
    fn schema_two_save_migrates_without_replacing_content_fingerprints() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "matching-content-fingerprint");
        old.schema_version = LEGACY_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-2 save should serialize");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-2 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.content_fingerprint, "matching-content-fingerprint");
        assert_eq!(envelope.ruleset_fingerprint, "ruleset-fingerprint");
        assert_eq!(envelope.payload.game.inventory, Inventory::default());
    }

    #[test]
    fn schema_three_save_migrates_default_attunement_state() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "matching-content-fingerprint");
        old.schema_version = SCHEMA_THREE_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-3 save should serialize");
        let legacy_text = text
            .replacen(",attuned_items:[]", "", 1)
            .replacen(",money:0,shops:{}", "", 1)
            .replacen(",claimed_loot_containers:[]", "", 1);
        assert_ne!(legacy_text, text, "fixture should omit newer state fields");

        let (envelope, migrated) = decode_save(
            &legacy_text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-3 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.content_fingerprint, "matching-content-fingerprint");
        assert_eq!(envelope.ruleset_fingerprint, "ruleset-fingerprint");
        assert!(envelope.payload.game.equipment.attuned_items().is_empty());
        assert_eq!(envelope.payload.game.money, Money::ZERO);
        assert!(envelope.payload.game.shops.is_empty());
    }

    #[test]
    fn schema_six_save_migrates_default_recipe_knowledge() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "matching-content-fingerprint");
        old.schema_version = SCHEMA_SIX_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-6 save should serialize");
        let legacy_text = text.replacen(",known_recipes:[]", "", 1);
        assert_ne!(legacy_text, text, "fixture should omit recipe knowledge");

        let (envelope, migrated) = decode_save(
            &legacy_text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-6 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.content_fingerprint, "matching-content-fingerprint");
        assert_eq!(envelope.ruleset_fingerprint, "ruleset-fingerprint");
        assert!(envelope.payload.game.known_recipes.is_empty());
    }

    #[test]
    fn schema_seven_save_migrates_its_existing_event_log() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut game = GameState::new(scene);
        game.event_log.push(GameEvent::TurnAdvanced { turn: 4 });
        let mut old = save_envelope(game, "matching-content-fingerprint");
        old.schema_version = SCHEMA_SEVEN_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-7 save should serialize");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-7 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(
            envelope.payload.game.event_log,
            vec![GameEvent::TurnAdvanced { turn: 4 }]
        );
    }

    #[test]
    fn schema_eight_rest_event_migrates_without_recovery_snapshots() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut game = GameState::new(scene);
        game.event_log.push(GameEvent::Rested {
            hp: 8,
            resources: std::collections::BTreeMap::new(),
            spell_slots: std::collections::BTreeMap::new(),
            temporary_spell_slots: std::collections::BTreeMap::new(),
            previous_exhaustion_levels: None,
            exhaustion_levels: None,
            provisions: std::collections::BTreeMap::new(),
        });
        let mut old = save_envelope(game, "matching-content-fingerprint");
        old.schema_version = SCHEMA_EIGHT_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-8 save should serialize");
        let legacy_text = text.replacen(
            ",previous_exhaustion_levels:None,exhaustion_levels:None,provisions:{},resources:{},spell_slots:{},temporary_spell_slots:{}",
            "",
            1,
        );
        assert_ne!(
            legacy_text, text,
            "fixture should omit rest recovery snapshots"
        );

        let (envelope, migrated) = decode_save(
            &legacy_text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-8 HP-only rest event should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(
            envelope.payload.game.event_log,
            vec![GameEvent::Rested {
                hp: 8,
                resources: std::collections::BTreeMap::new(),
                spell_slots: std::collections::BTreeMap::new(),
                temporary_spell_slots: std::collections::BTreeMap::new(),
                previous_exhaustion_levels: None,
                exhaustion_levels: None,
                provisions: std::collections::BTreeMap::new(),
            }]
        );
    }

    #[test]
    fn current_save_round_trips_known_recipes() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let recipe = ContentId::new("academy.recipe.mending-salve").expect("valid recipe ID");
        let mut game = GameState::new(scene);
        game.known_recipes.insert(recipe.clone());
        let text = ron::ser::to_string(&save_envelope(game, "matching-content-fingerprint"))
            .expect("current save should serialize");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("current save should decode");

        assert!(!migrated);
        assert!(envelope.payload.game.known_recipes.contains(&recipe));
    }

    #[test]
    fn campaign_quests_track_story_choices_and_resume_with_their_rewards() {
        use crate::action::UiAction;
        use storyforge_core::{QuestState, apply_events_with_crafting_and_quest_rules};

        let (mut app, save_dir) = level_up_fixture(1);
        let mut campaign = app.campaign.take().unwrap();
        campaign.quests = ron::from_str(include_str!(
            "../../storyforge-content/tests/fixtures/academy-quests.ron"
        ))
        .unwrap();
        let mut initial = app.engine.state().clone();
        let character = initial.character.take().unwrap();
        initial.player_character = Some(crate::headless_character(10));
        app.engine = campaign_engine(initial.clone(), &campaign).unwrap();
        app.campaign = Some(campaign);
        let main = ContentId::new("academy.quest.practice-ring").unwrap();
        let side = ContentId::new("academy.quest.field-notes").unwrap();
        let recipe = ContentId::new("academy.recipe.mending-tonic").unwrap();

        app.engine.dispatch(GameCommand::InstallCharacterAggregate {
            character: Box::new(character),
        });
        assert_eq!(app.engine.state().quests[&main].state, QuestState::Active);
        assert!(!app.engine.state().quests.contains_key(&side));
        app.update(UiAction::OpenJournal);
        assert!(rendered_journal(&app).contains("Reach the grounds by the service stair."));
        assert!(!rendered_journal(&app).contains("Step into the practice ring."));
        app.update(UiAction::MoveRight);
        assert!(rendered_journal(&app).contains("No quests in this category."));
        app.update(UiAction::Back);

        app.select_focus(Focus::Actions);
        for _ in 0..3 {
            app.update(UiAction::MoveDown);
        }
        app.update(UiAction::Confirm);
        assert_eq!(app.engine.state().quests[&side].state, QuestState::Active);
        app.update(UiAction::OpenJournal);
        let side_panel = rendered_journal(&app);
        assert!(side_panel.contains("Field notes [Active]"));
        assert!(!side_panel.contains("Include Iren's account"));
        app.update(UiAction::Back);
        app.update(UiAction::Confirm);
        let state = app.engine.state();
        assert_eq!(state.quests[&main].state, QuestState::Completed);
        assert_eq!(state.quests[&side].state, QuestState::Completed);
        assert_eq!(state.flags.get("reported_to_practice"), Some(&1));
        assert!(state.known_recipes.contains(&recipe));

        let campaign = app.campaign.as_ref().unwrap();
        let mut replayed = initial;
        apply_events_with_crafting_and_quest_rules(
            &mut replayed,
            &state.event_log,
            &campaign.ruleset.inventory_rules().unwrap(),
            &campaign.loot_rules().unwrap(),
            &campaign.ruleset.catalog,
            &storyforge_core::MagicRules::default(),
            &campaign.crafting_rules().unwrap(),
            &campaign.quest_rules().unwrap(),
        );
        assert_eq!(replayed.quests, state.quests);
        assert_eq!(replayed.known_recipes, state.known_recipes);
        let save = super::load_save(campaign).unwrap().envelope.unwrap();
        assert_eq!(save.payload.game.quests, state.quests);
        assert_eq!(save.payload.game.known_recipes, state.known_recipes);
        app.engine = campaign_engine(save.payload.game, campaign).unwrap();
        app.update(UiAction::OpenJournal);
        for _ in 0..4 {
            app.update(UiAction::MoveRight);
        }
        let completed = rendered_journal(&app);
        assert!(completed.contains("Find the practice ring [Completed]"));
        assert!(completed.contains("Field notes [Completed]"));
        fs::remove_dir_all(save_dir).unwrap();
    }

    fn rendered_journal(app: &App) -> String {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| crate::ui::render(frame, app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|row| {
                (0..buffer.area.width)
                    .map(|column| buffer[(column, row)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn current_save_round_trips_quest_progress_and_events() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let quest = ContentId::new("academy.quest.first-lesson").expect("valid quest ID");
        let progress = storyforge_core::QuestProgress {
            state: storyforge_core::QuestState::Active,
            objectives: std::collections::BTreeMap::from([(
                "attend-lesson".to_owned(),
                storyforge_core::ObjectiveState::Active,
            )]),
            applied_rewards: std::collections::BTreeSet::new(),
        };
        let mut game = GameState::new(scene);
        game.quests.insert(quest.clone(), progress.clone());
        game.event_log.push(GameEvent::QuestSchool(Box::new(
            storyforge_core::QuestSchoolEvent::ProgressChanged {
                quest: quest.clone(),
                previous: None,
                current: progress.clone(),
                transitions: vec![
                    storyforge_core::QuestEvent::QuestStarted {
                        quest: quest.clone(),
                    },
                    storyforge_core::QuestEvent::ObjectiveStateChanged {
                        quest: quest.clone(),
                        objective: "attend-lesson".to_owned(),
                        previous: storyforge_core::ObjectiveState::Locked,
                        current: storyforge_core::ObjectiveState::Active,
                    },
                ],
            },
        )));
        let text = ron::ser::to_string(&save_envelope(game, "matching-content-fingerprint"))
            .expect("current save should serialize quest state");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("current save should decode quest state");

        assert!(!migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.payload.game.quests.get(&quest), Some(&progress));
        assert!(matches!(
            envelope.payload.game.event_log.as_slice(),
            [GameEvent::QuestSchool(_)]
        ));
    }

    #[test]
    fn current_save_round_trips_a_level_up_event() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let class_id = ContentId::new("ww.casting.willpower").expect("valid class ID");
        let mut game = GameState::new(scene);
        game.event_log.push(GameEvent::CharacterLeveledUp {
            selection: Box::new(LevelUpSelection {
                class_id,
                roll_hit_points: false,
                new_cantrips: Vec::new(),
                new_spells: Vec::new(),
                replacements: Vec::new(),
                new_metamagic: Vec::new(),
                new_feature_choices: std::collections::BTreeMap::from([(
                    ContentId::new("ww.category.test-school").expect("valid category ID"),
                    vec![ContentId::new("ww.school.test-charms").expect("valid option ID")],
                )]),
            }),
            previous_level: 1,
            current_level: 2,
            magic_events: Vec::new(),
            hit_point_roll: None,
        });
        let text =
            ron::ser::to_string(&save_envelope(game.clone(), "matching-content-fingerprint"))
                .expect("schema-11 save should serialize");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-11 save should load");

        assert!(!migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.payload.game.event_log, game.event_log);
    }

    #[test]
    fn schema_ten_save_migrates_with_empty_quest_progress() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "matching-content-fingerprint");
        old.schema_version = PREVIOUS_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-10 save should serialize");
        assert!(
            !text.contains("quests:"),
            "schema-10 saves should not contain quest progress"
        );

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-10 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert!(envelope.payload.game.quests.is_empty());
    }

    #[test]
    fn schema_nine_migrates_combat_with_no_condition_state() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut game = GameState::new(scene);
        game.combat = Some(CombatState::from_setup(DuelSetup {
            encounter_id: ContentId::new("academy.encounter.test").expect("valid encounter ID"),
            enemy_name: "Training Dummy".to_owned(),
            enemy_hp: 10,
            enemy_ac: 10,
            enemy_attack_bonus: 0,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage_resistances: Vec::new(),
            enemy_damage_immunities: Vec::new(),
            enemy_damage_vulnerabilities: Vec::new(),
            enemy_held_objects: Vec::new(),
            enemy_basic_attack_damage_type: None,
            enemy_ability_check_modifiers: std::collections::BTreeMap::new(),
            movement: None,
            enemy_spell_action: None,
            enemy_damage: DiceRollRequest {
                label: "dummy hit".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            escape_dc: 10,
            victory_target: None,
            escape_target: None,
            defeat_target: None,
            item_name: "Potion".to_owned(),
            opponent: None,
            item_heal: 4,
        }));
        let mut old = save_envelope(game, "matching-content-fingerprint");
        old.schema_version = SCHEMA_NINE_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-9 save should serialize");
        let legacy_text = text.replacen(",conditions:[]", "", 1);
        assert_ne!(legacy_text, text, "fixture should omit combat conditions");

        let (envelope, migrated) = decode_save(
            &legacy_text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-9 combat should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert!(
            envelope
                .payload
                .game
                .combat
                .as_ref()
                .expect("combat should persist")
                .conditions
                .is_empty()
        );
    }

    #[test]
    fn schema_five_save_migrates_default_claimed_loot_and_recipe_state() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "matching-content-fingerprint");
        old.schema_version = SCHEMA_FIVE_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-5 save should serialize");
        let legacy_text = text
            .replacen(",claimed_loot_containers:[]", "", 1)
            .replacen(",known_recipes:[]", "", 1);
        assert_ne!(
            legacy_text, text,
            "fixture should omit newer gameplay state"
        );

        let (envelope, migrated) = decode_save(
            &legacy_text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-5 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert!(envelope.payload.game.claimed_loot_containers.is_empty());
        assert!(envelope.payload.game.known_recipes.is_empty());
    }

    #[test]
    fn schema_four_save_migrates_default_currency_and_shop_state() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "matching-content-fingerprint");
        old.schema_version = SCHEMA_FOUR_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-4 save should serialize");
        let legacy_text = text.replacen(",money:0,shops:{}", "", 1).replacen(
            ",claimed_loot_containers:[]",
            "",
            1,
        );
        assert_ne!(
            legacy_text, text,
            "fixture should omit currency, shops, and loot state"
        );

        let (envelope, migrated) = decode_save(
            &legacy_text,
            "academy-demo",
            "matching-content-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.4",
            "ruleset-fingerprint",
        )
        .expect("schema-4 save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.content_fingerprint, "matching-content-fingerprint");
        assert_eq!(envelope.ruleset_fingerprint, "ruleset-fingerprint");
        assert_eq!(envelope.payload.game.money, Money::ZERO);
        assert!(envelope.payload.game.shops.is_empty());
        assert!(envelope.payload.game.claimed_loot_containers.is_empty());
    }

    #[test]
    fn disk_save_resumes_after_a_multi_die_roll() {
        let directory = temporary_save_dir();
        let path = directory.join(".storyforge-save.ron");
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut original = GameEngine::new(GameState::new(scene), 42);
        original.dispatch(GameCommand::RollDice {
            request: Box::new(DiceRollRequest {
                label: "save fixture".to_owned(),
                dice: vec![DiceGroup { count: 3, sides: 6 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            }),
        });
        let text = ron::ser::to_string(&save_envelope(
            original.state().clone(),
            "fixture-fingerprint",
        ))
        .expect("save should serialize");
        recoverable_write(&path, &text).expect("save should write");
        let (loaded, migrated) = read_save(
            &path,
            "academy-demo",
            "fixture-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.2",
            "ruleset-fingerprint",
        )
        .expect("save should reload");
        let expected = original.next_random_u32();

        let mut resumed = GameEngine::new(loaded.payload.game, 999);

        assert!(!migrated);
        assert_eq!(resumed.next_random_u32(), expected);
        fs::remove_dir_all(directory).expect("test save directory should be removable");
    }

    #[test]
    fn corrupt_save_can_be_archived_without_blocking_a_new_game() {
        let directory = temporary_save_dir();
        let path = directory.join(".storyforge-save.ron");
        fs::write(&path, "not RON").expect("corrupt save should be writable");

        let archived = archive_save(&path).expect("corrupt save should be archived");

        assert!(!path.exists());
        assert!(archived.exists());
        fs::remove_dir_all(directory).expect("test save directory should be removable");
    }

    #[test]
    fn focus_next_should_cycle_through_panels_and_skip_closed_inventory() {
        let mut app = App::default();

        app.select_focus(Focus::Actions);
        assert_eq!(app.focus, Focus::Actions);
        assert_eq!(app.selected_tab, 0);

        app.select_focus(Focus::Character);
        assert_eq!(app.selected_tab, 1);

        app.select_focus(Focus::Quest);
        assert_eq!(app.selected_tab, 2);

        app.select_focus(Focus::Log);
        assert_eq!(app.selected_tab, 3);

        // Inventory is closed, so next from Log wraps back to Story.
        app.select_focus(app.next_focus());
        assert_eq!(app.focus, Focus::Story);
        // Story is not a detail panel, so selected_tab stays where it was.
        assert_eq!(app.selected_tab, 3);
    }

    #[test]
    fn focus_previous_should_include_inventory_when_open() {
        let mut app = App {
            inventory_open: true,
            ..App::default()
        };

        app.select_focus(Focus::Story);

        app.select_focus(app.previous_focus());
        assert_eq!(app.focus, Focus::Inventory);
    }

    #[test]
    fn inventory_open_should_appear_in_the_focus_ring() {
        let mut app = App {
            inventory_open: true,
            focus: Focus::Log,
            ..App::default()
        };

        app.select_focus(app.next_focus());
        assert_eq!(app.focus, Focus::Inventory);

        app.select_focus(app.next_focus());
        assert_eq!(app.focus, Focus::Story);
    }

    #[test]
    fn next_theme_should_cycle_theme_id_and_refresh_theme() {
        let mut app = App::default();

        assert_eq!(app.theme_id, ThemeId::Neutral);
        assert_eq!(app.theme.background, Theme::default().background);

        app.update(crate::action::UiAction::NextTheme);
        assert_eq!(app.theme_id, ThemeId::Lion);
        assert_eq!(app.theme.background, Theme::lion().background);

        app.update(crate::action::UiAction::NextTheme);
        assert_eq!(app.theme_id, ThemeId::Raven);
        assert_eq!(app.theme.background, Theme::raven().background);

        app.update(crate::action::UiAction::NextTheme);
        assert_eq!(app.theme_id, ThemeId::Badger);
        assert_eq!(app.theme.background, Theme::badger().background);

        app.update(crate::action::UiAction::NextTheme);
        assert_eq!(app.theme_id, ThemeId::Serpent);
        assert_eq!(app.theme.background, Theme::serpent().background);

        app.update(crate::action::UiAction::NextTheme);
        assert_eq!(app.theme_id, ThemeId::Lion);
        assert_eq!(app.theme.background, Theme::lion().background);
    }

    #[test]
    fn spell_cast_immunity_message_detects_typed_damage_applications() {
        let damage = storyforge_core::SpellEffectApplication::Damage {
            target: CombatTarget::Enemy,
            damage_type: ContentId::new("ww.damage.fire").unwrap(),
            roll: storyforge_core::DiceRoll {
                request: DiceRollRequest {
                    label: "test damage".to_owned(),
                    dice: vec![DiceGroup { count: 1, sides: 4 }],
                    modifier: 0,
                    mode: RollMode::Normal,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: None,
                },
                dice: vec![storyforge_core::RolledDie {
                    sides: 4,
                    value: 3,
                    kept: true,
                }],
                total: 3,
            },
            bonus_dice: Vec::new(),
            damage_multiplier: 0,
            half_damage: false,
            damage_resisted: false,
            damage_vulnerable: false,
            damage_immune: true,
            previous_hit_points: 10,
            current_hit_points: 10,
            concentration_save: None,
        };
        let event = GameEvent::TargetedSpellCast(Box::new(storyforge_core::TargetedSpellCast {
            target: CombatTarget::Enemy,
            area_center_feet_from_player: None,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
            magic_events: Vec::new(),
            applications: vec![damage],
        }));

        assert!(App::spell_cast_has_immune_damage(&[event]));
    }
}
