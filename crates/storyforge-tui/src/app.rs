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
    AbilityAdjustmentGrant, AbilityGenerationMethod, AbilityScores, CastingStyle,
    CharacterAggregate, CharacterChoiceKind, CharacterCreationState, CharacterOptionDefinition,
    CharacterResource, ClassMagicProfile, ClassMagicProgression, CombatAction, CombatTarget,
    ContentId, CraftingRules, CreationCatalog as CoreCreationCatalog, CreationCommand,
    CreationEvent, CreationStage, CreationStepDefinition, CreationStepKind, DiceGroup, DiceRoll,
    EquipmentSlot, FlexibleCastingAction, FlexibleCastingProfile, GameCommand, GameEngine,
    GameEvent, GameState, InventoryRules, ItemCommand, ItemEvent, ItemInstance, ItemInstanceId,
    ItemQuality, ItemUseEffect, LevelUpChoiceGrant, LevelUpSelection, LevelUpSpellReplacement,
    LootRules, MagicCommand, MagicEvent, MagicRules, Money, PlayerCharacter, PriceModifiers,
    RulesetCatalog, SceneChoiceSelection, SpellCastResolution, SpellDefinition, SpellEffect,
    SpellPreparation, ability_adjustment_grants, apply_creation_events, apply_option,
    complete_character, complete_configured_character, creation_predicate_matches,
    creation_step_is_available, eligible_bonus_spells, handle_creation_command_with_catalog,
    scene_condition_matches,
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

    /// Condition selected for a typed one-condition cure effect.
    pub(crate) spellbook_cast_condition: Option<ContentId>,

    /// Slot selected for a staged leveled spell.
    pub(crate) spellbook_cast_slot: Option<u8>,

    /// Signature Spell resource selected instead of a spell slot.
    pub(crate) spellbook_cast_free_resource: Option<ContentId>,

    /// Learned Metamagic options staged for the pending spell cast.
    pub(crate) spellbook_cast_metamagic_options: Vec<ContentId>,

    /// Fierce Spell level increase staged for the pending cast.
    pub(crate) spellbook_cast_fierce_spell_level_increase: u8,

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
    previous_srd_fingerprints: Option<(&'a str, &'a str)>,
    ruleset_catalog: Option<&'a RulesetCatalog>,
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
    .with_shop_locations(shop_locations))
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
        || !matches!(
            campaign.ruleset.manifest.version.as_str(),
            "1.4-storyforge.27" | "1.4-storyforge.28" | "1.4-storyforge.29" | "1.4-storyforge.30"
                | "1.4-storyforge.31" | "1.4-storyforge.32" | "1.4-storyforge.33" | "1.4-storyforge.34" | "1.4-storyforge.35" | "1.4-storyforge.36" | "1.4-storyforge.37" | "1.4-storyforge.38" | "1.4-storyforge.39" | "1.4-storyforge.40" | "1.4-storyforge.41" | "1.4-storyforge.42" | "1.4-storyforge.43" | "1.4-storyforge.44" | "1.4-storyforge.45" | "1.4-storyforge.46"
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
        ) || (campaign_id == "academy-demo"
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

fn backfill_academy_rain_wraith_saving_throws(game: &mut GameState) -> bool {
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
    let modifiers = &mut combat.setup.enemy_saving_throw_modifiers;
    let mut changed = false;
    if let std::collections::btree_map::Entry::Vacant(entry) = modifiers.entry(dexterity) {
        entry.insert(2);
        changed = true;
    }
    if let std::collections::btree_map::Entry::Vacant(entry) = modifiers.entry(strength) {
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
    let srd_upgrade = previous_srd_fingerprints.is_some_and(|(ruleset, campaign)| {
        previous_ruleset_version == "0.1.0"
            && envelope.ruleset_fingerprint == ruleset
            && envelope.content_fingerprint == campaign
    });
    if !wands_upgrade && !srd_upgrade {
        return false;
    }
    if wands_upgrade {
        backfill_signature_spell_resources(&mut envelope.payload.game);
        if let Some(catalog) = ruleset_catalog {
            backfill_school_bonus_spells(&mut envelope.payload.game, catalog);
        }
    }
    if academy_upgrade {
        backfill_academy_rain_wraith_saving_throws(&mut envelope.payload.game);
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

fn previous_srd_fingerprint(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<&'static str> {
    if ruleset.manifest.version != "0.1.1" {
        return None;
    }
    match (id, ruleset.fingerprint.as_str()) {
        (
            "storyforge.dnd5e-2014-srd",
            "c43317ee0bda9cbf5ee43fcd1fd681d75111687e39d272c7f2c450ab8e786571",
        ) => Some("ad5cbaaeebe600ca7e697a74dd3dd420a8d46e3bfd1dd239c438731e9aecae6d"),
        (
            "storyforge.dnd5e-2024-srd",
            "0bab935828f2226c91b4efc9e23daabe4a0d16a92f165610e1dd456ef98242de",
        ) => Some("c575bb555d83130f9d0e7ea64eca6e0f5c48ba5c60046080771b6c9ce553a63d"),
        _ => None,
    }
}

fn load_save_from_paths(campaign: &LoadedCampaign) -> Result<LoadedSave> {
    let path = save_path(campaign);
    let backup = backup_path(&path);
    let ruleset_id = campaign.ruleset.manifest.id.to_string();
    let previous_srd = previous_srd_fingerprint(&ruleset_id, &campaign.ruleset);
    let previous_campaign = previous_srd.map(|ruleset| campaign.fingerprint_with_ruleset(ruleset));
    let compatibility = SaveCompatibility {
        campaign_id: &campaign.manifest.id,
        content_fingerprint: &campaign.fingerprint,
        ruleset_id: &ruleset_id,
        ruleset_version: &campaign.ruleset.manifest.version,
        ruleset_fingerprint: &campaign.ruleset.fingerprint,
        previous_srd_fingerprints: previous_srd.zip(previous_campaign.as_deref()),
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
            spellbook_cast_condition: None,
            spellbook_cast_slot: None,
            spellbook_cast_free_resource: None,
            spellbook_cast_metamagic_options: Vec::new(),
            spellbook_cast_fierce_spell_level_increase: 0,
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
        self.spellbook_cast_condition = None;
        self.spellbook_cast_free_resource = None;
        self.spellbook_cast_slot = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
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

    /// Toggles a selected leveled spell through the root preparation command.
    fn toggle_spell_preparation(&mut self) {
        match self.spellbook_preparation_policy() {
            Ok(Some(SpellPreparation::Prepared { .. })) => {}
            Ok(Some(SpellPreparation::KnownSpells)) => {
                self.creation_message = Some(
                    "This profile uses spells known; it does not prepare spells at rest."
                        .to_owned(),
                );
                return;
            }
            Ok(None) => {
                self.creation_message = Some(
                    "No spell preparation profile is configured for this character.".to_owned(),
                );
                return;
            }
            Err(reason) => {
                self.creation_message = Some(format!("Spell preparation is unavailable: {reason}"));
                return;
            }
        }

        let Some(spell_id) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| spell.id.clone())
        else {
            return;
        };
        if self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .is_some_and(|spell| spell.level == 0)
        {
            self.creation_message =
                Some("Cantrips are always known and cannot be prepared.".to_owned());
            return;
        }
        let Some(character) = self.engine.state().character.as_ref() else {
            return;
        };
        let mut prepared = character.spellcasting.prepared_spells.clone();
        if prepared.contains(&spell_id) {
            prepared.retain(|spell| spell != &spell_id);
        } else {
            prepared.push(spell_id);
        }
        self.dispatch_magic_command(
            MagicCommand::PrepareSpells { spells: prepared },
            "Prepared spells updated.",
        );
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
        if let Some((resource, cast_level)) =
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
        let learned = character.selections.get(category);
        campaign
            .ruleset
            .catalog
            .options
            .iter()
            .filter(|option| {
                &option.category == category
                    && option.metamagic.is_some()
                    && learned.is_some_and(|selected| selected.contains(&option.id))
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
        let fierce_cost = self
            .engine
            .state()
            .character
            .as_ref()
            .and_then(|character| {
                let [class] = character.classes.as_slice() else {
                    return None;
                };
                self.campaign
                    .as_ref()?
                    .ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == class.class_id)?
                    .fierce_spell
                    .as_ref()
                    .map(|feature| {
                        self.spellbook_cast_fierce_spell_level_increase
                            .saturating_mul(feature.sorcery_points_per_level)
                    })
            })
            .unwrap_or_default();
        let cost = resolution.sorcery_points_spent.saturating_sub(fierce_cost);
        let unit = if cost == 1 {
            "Sorcery Point"
        } else {
            "Sorcery Points"
        };
        Some(format!("Metamagic: {titles} ({cost} {unit})"))
    }

    fn spellbook_cast_preview(&self) -> Result<SpellCastResolution, String> {
        self.spellbook_cast_preview_with_fierce(self.spellbook_cast_fierce_spell_level_increase)
    }

    fn spellbook_cast_preview_with_fierce(
        &self,
        fierce_spell_level_increase: u8,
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
        let command = if fierce_spell_level_increase > 0 {
            MagicCommand::CastSpellWithAdjustments {
                spell: spell.id.clone(),
                slot_level: self.spellbook_cast_slot,
                free_cast_resource: self.spellbook_cast_free_resource.clone(),
                character_level: self.spellbook_character_level(),
                metamagic_options: self.spellbook_cast_metamagic_options.clone(),
                fierce_spell_level_increase,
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
        let Some((spell_level, targets)) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| (spell.level, spell.casting.targets))
        else {
            self.creation_message = Some("Select a known spell first.".to_owned());
            return;
        };
        if !targets.allows_player() && !self.spellbook_can_target_opponent_at_level(targets, 9) {
            let range = match targets {
                storyforge_core::SpellTargets::VisibleLivingWithin { feet }
                | storyforge_core::SpellTargets::VisibleCreatureWithin { feet }
                | storyforge_core::SpellTargets::OpponentWithin { feet }
                | storyforge_core::SpellTargets::BeingOrBeastWithin { feet, .. } => feet,
                storyforge_core::SpellTargets::AnyActor => 0,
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
            if !targets.allows_player() || self.spellbook_can_target_opponent(targets) {
                CombatTarget::Enemy
            } else {
                CombatTarget::Player
            };
        self.spellbook_cast_pending = true;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_metamagic_cursor = 0;
        self.creation_message = None;
        match self.spellbook_cast_preview() {
            Ok(resolution) if resolution.effects.is_empty() => {
                self.spellbook_cast_pending = false;
                self.creation_message =
                    Some("This spell has no implemented effect to resolve yet.".to_owned());
            }
            Ok(resolution)
                if !resolution.effects.iter().any(SpellEffect::requires_target)
                    && self.engine.state().combat.is_some() =>
            {
                self.spellbook_cast_pending = false;
                self.creation_message =
                    Some("Story-flag spells are unavailable during a duel.".to_owned());
            }
            Ok(_) => {}
            Err(reason) => {
                self.spellbook_cast_pending = false;
                self.creation_message = Some(reason);
            }
        }
    }

    fn cycle_spellbook_cast_target(&mut self) {
        if !self.spellbook_can_cycle_cast_target() {
            return;
        }
        self.spellbook_cast_target = match self.spellbook_cast_target {
            CombatTarget::Player => CombatTarget::Enemy,
            CombatTarget::Enemy => CombatTarget::Player,
        };
        self.spellbook_cast_condition = None;
    }

    fn cycle_spellbook_condition_cure(&mut self, direction: isize) {
        if !self.spellbook_cast_pending || self.spellbook_metamagic_selection_open {
            return;
        }
        let choices = self.spellbook_curable_conditions();
        let choice_count = choices.len() + 1;
        if choice_count <= 1 {
            self.creation_message =
                Some("No eligible condition is active on this target.".to_owned());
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

    fn spellbook_curable_conditions(&self) -> Vec<ContentId> {
        let Ok(resolution) = self.spellbook_cast_preview() else {
            return Vec::new();
        };
        let Some(combat) = self.engine.state().combat.as_ref() else {
            return Vec::new();
        };
        let allowed = resolution.effects.iter().find_map(|effect| match effect {
            SpellEffect::RemoveOneCondition { conditions } => Some(conditions),
            _ => None,
        });
        let Some(allowed) = allowed else {
            return Vec::new();
        };
        allowed
            .iter()
            .filter(|condition| {
                combat.conditions.iter().any(|active| {
                    active.target == self.spellbook_cast_target && active.condition == **condition
                })
            })
            .cloned()
            .collect()
    }

    pub(crate) fn spellbook_condition_cure_summary(&self) -> Option<String> {
        if !self.spellbook_cast_pending {
            return None;
        }
        let resolution = self.spellbook_cast_preview().ok()?;
        if !resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::RemoveOneCondition { .. }))
        {
            return None;
        }
        if self.spellbook_curable_conditions().is_empty() {
            return Some("No eligible condition is active on this target.".to_owned());
        }
        let Some(condition) = self.spellbook_cast_condition.as_ref() else {
            return Some("No condition selected to cure. Use [ or ] to choose one.".to_owned());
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
        Some(format!("Cure selected: {title}. Use [ or ] to change."))
    }

    fn spellbook_can_target_opponent(&self, targets: storyforge_core::SpellTargets) -> bool {
        self.spellbook_can_target_opponent_at_level(targets, self.spellbook_cast_slot.unwrap_or(0))
    }

    fn spellbook_can_target_opponent_at_level(
        &self,
        targets: storyforge_core::SpellTargets,
        effective_spell_level: u8,
    ) -> bool {
        self.engine.state().combat.as_ref().is_some_and(|combat| {
            combat.outcome.is_none()
                && targets.allows_opponent_at_level(combat.setup.opponent, effective_spell_level)
        })
    }

    pub(crate) fn spellbook_can_cycle_cast_target(&self) -> bool {
        self.spellbook_cast_targets_actor()
            && self
                .spellbook_entries()
                .get(self.spellbook_selected)
                .is_some_and(|spell| {
                    spell.casting.targets.allows_player()
                        && self.spellbook_can_target_opponent(spell.casting.targets)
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
        }
    }

    fn confirm_spellbook_cast(&mut self) {
        if !self.spellbook_cast_pending {
            return;
        }
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| spell.id.clone())
        else {
            self.spellbook_cast_pending = false;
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
        self.spellbook_cast_condition = None;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = match self.persist_save() {
            Ok(()) => Some("Spell cast resolved.".to_owned()),
            Err(error) => Some(format!("Spell cast succeeded, but save failed: {error}")),
        };
    }

    fn spellbook_cast_command(
        &self,
        spell: ContentId,
        resolution: &SpellCastResolution,
    ) -> GameCommand {
        let metamagic_options = self.spellbook_cast_metamagic_options.clone();
        let has_metamagic = !metamagic_options.is_empty();
        let fierce_spell_level_increase = resolution.fierce_spell_level_increase;
        let has_condition_cure = resolution
            .effects
            .iter()
            .any(|effect| matches!(effect, SpellEffect::RemoveOneCondition { .. }));
        if resolution.effects.iter().any(SpellEffect::requires_target) {
            if fierce_spell_level_increase > 0 || has_condition_cure {
                return GameCommand::CastSpellAtTargetWithAdjustments {
                    spell,
                    slot_level: self.spellbook_cast_slot,
                    free_cast_resource: self.spellbook_cast_free_resource.clone(),
                    character_level: self.spellbook_character_level(),
                    target: self.spellbook_cast_target,
                    metamagic_options,
                    fierce_spell_level_increase,
                    condition_to_remove: self.spellbook_cast_condition.clone(),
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
        } else if fierce_spell_level_increase > 0 {
            GameCommand::Magic(Box::new(MagicCommand::CastSpellWithAdjustments {
                spell,
                slot_level: self.spellbook_cast_slot,
                free_cast_resource: self.spellbook_cast_free_resource.clone(),
                character_level: self.spellbook_character_level(),
                metamagic_options,
                fierce_spell_level_increase,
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
        Some(
            resolution
                .effects
                .iter()
                .map(spell_effect_preview)
                .collect::<Vec<_>>()
                .join("\n"),
        )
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
        let incomplete_feature_choice = workflow.feature_choices.iter().find_map(|grant| {
            let count = workflow
                .selection
                .new_feature_choices
                .get(&grant.category)
                .map_or(0, Vec::len);
            (count < usize::from(grant.minimum) || count > usize::from(grant.maximum))
                .then(|| (grant.category.clone(), grant.minimum, grant.maximum, count))
        });
        if let Some((category, minimum, maximum, count)) = incomplete_feature_choice {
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

    /// Applies a spellbook action through authoritative core events and saves success.
    fn dispatch_magic_command(&mut self, command: MagicCommand, success: &str) {
        let events = self.engine.dispatch(GameCommand::Magic(Box::new(command)));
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
        self.creation_message = match self.persist_save() {
            Ok(()) => Some(success.to_owned()),
            Err(error) => Some(error.to_string()),
        };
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

            UiAction::OpenCharacter if self.screen == Screen::Creation => {}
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

            UiAction::OpenJournal if self.screen == Screen::Creation => {
                self.screen = Screen::Creation;
            }
            UiAction::OpenJournal => self.screen = Screen::Journal,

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
                self.spellbook_cast_condition = None;
                self.spellbook_cast_free_resource = None;
                self.spellbook_cast_slot = None;
                self.spellbook_cast_metamagic_options.clear();
                self.spellbook_cast_fierce_spell_level_increase = 0;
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

            UiAction::Rest => self.dispatch_world_command(GameCommand::Rest),

            UiAction::ShortRest => self.dispatch_world_command(GameCommand::ShortRest),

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
                self.spellbook_cast_condition = None;
                self.spellbook_cast_free_resource = None;
                self.spellbook_cast_slot = None;
                self.spellbook_cast_metamagic_options.clear();
                self.spellbook_cast_fierce_spell_level_increase = 0;
                self.spellbook_metamagic_selection_open = false;
                self.creation_message = None;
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
                        choice_count: Self::combat_action_count(),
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
                        choice_count: Self::combat_action_count(),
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
                    self.toggle_spell_preparation();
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
                            option.prerequisites.iter().all(|predicate| {
                                creation_predicate_matches(
                                    &self.creation,
                                    predicate,
                                    &campaign.ruleset.catalog.options,
                                )
                            })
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
            let action = Self::combat_action(self.engine.state().selected_choice);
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

    /// Returns the number of actions in the minimal duel action bar.
    const fn combat_action_count() -> usize {
        4
    }

    /// Maps the shared selection cursor to a deterministic combat action.
    pub(crate) fn combat_action(selected: usize) -> CombatAction {
        match selected % Self::combat_action_count() {
            0 => CombatAction::CastCantrip,
            1 => CombatAction::CastLeveledSpell,
            2 => CombatAction::UseItem,
            3 => CombatAction::AttemptEscape,
            _ => unreachable!("combat action count is four"),
        }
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
fn spell_effect_preview(effect: &SpellEffect) -> String {
    match effect {
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => damage_spell_effect_preview(dice, damage_type, *double_damage_to_magic_resistance),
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
        } => {
            let ability = ability
                .as_str()
                .rsplit('.')
                .next()
                .unwrap_or(ability.as_str());
            let success = on_success
                .iter()
                .map(|effect| saving_throw_success_effect_preview(effect, *half_damage_on_success))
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
        SpellEffect::Healing { dice } => format!("Restore {} hit points", dice_expression(dice)),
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
        } => condition_spell_effect_preview(condition, *rounds, ends_on_save.as_ref()),
        SpellEffect::RemoveCondition { condition } => format!("Remove {condition}"),
        SpellEffect::RemoveOneCondition { .. } => {
            "Optionally remove one eligible condition from the target".to_owned()
        }
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
        } => format!(
            "Push the duel opponent {base_feet} ft + {casting_modifier_multiplier} ft × spellcasting modifier"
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
    }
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

fn condition_spell_effect_preview(
    condition: &ContentId,
    rounds: u16,
    ends_on_save: Option<&ContentId>,
) -> String {
    let ending = ends_on_save.map_or_else(String::new, |ability| {
        let ability = ability.as_str().rsplit('.').next().unwrap_or(ability.as_str());
        format!(
            "; the target can end it with a {ability} save against spell save DC at the end of its turn"
        )
    });
    format!("Apply {condition} for {rounds} rounds{ending}")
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
        CreationCategoryDefinition, DiceGroup, DiceRollRequest, DuelSetup, Equipment,
        EquipmentSlot, GameCommand, GameEngine, GameEvent, GameState, Inventory,
        InventoryItemRules, InventoryRules, ItemDefinition, ItemKind, ItemQuality,
        LevelUpChoiceGrant, LevelUpSelection, MagicEvent, Money, PriceModifiers, RollMode, Shop,
        SpellEffect, SpellPreparation, SpellUpcastStep, WorldState,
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
    fn standalone_wands_wizards_spell_patch_is_save_compatible() {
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
        campaign
            .ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("selected spell should exist")
            .effects = vec![effect];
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
    fn spellbook_preparation_uses_root_rules_and_persists_the_selection() {
        let (mut app, spell_id, save_dir) = spellbook_fixture(
            SpellPreparation::Prepared { capacity: 1 },
            true,
            SpellEffect::RestoreResource {
                resource: ContentId::new("test.resource.focus").unwrap(),
                amount: 1,
            },
        );
        app.update(crate::action::UiAction::OpenSpellbook);
        app.update(crate::action::UiAction::Confirm);

        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .unwrap()
                .spellcasting
                .prepared_spells,
            vec![spell_id]
        );
        let save_path = save_dir.join(".storyforge-save.ron");
        assert!(save_path.exists(), "prepared spells should be saved");
        fs::remove_dir_all(save_dir).expect("temporary save directory should be removed");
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 150,
            magical_resistance: false,
        });
        state.combat = Some(CombatState::from_setup(setup));
        state.player_character = Some(crate::headless_character(3));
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

        app.update(UiAction::Confirm);
        let state = app.engine.state();
        assert!(state.player_character.as_ref().unwrap().hp > 1);
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&1].current,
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
            [DiceGroup { count: 2, sides: 4 }]
        );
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
        state.player_character = Some(crate::headless_character(3));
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
        let mut combat = CombatState::from_setup(DuelSetup {
            encounter_id: ContentId::new("test.encounter.reparifors-cure").unwrap(),
            enemy_name: "Training Shade".to_owned(),
            enemy_hp: 20,
            enemy_ac: 25,
            enemy_attack_bonus: -20,
            enemy_saving_throw_modifiers: std::collections::BTreeMap::new(),
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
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
                condition: ContentId::new("ww.condition.conjunctivia").unwrap(),
                rounds_remaining: 5,
                ends_on_save: Some(ContentId::new("core.ability.constitution").unwrap()),
                save_dc: Some(13),
            },
            storyforge_core::CombatCondition {
                target: CombatTarget::Player,
                condition: ContentId::new("ww.condition.petrificus-paralyzed").unwrap(),
                rounds_remaining: 5,
                ends_on_save: None,
                save_dc: None,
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
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 0,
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
                .contains("Blinded (Conjunctivia)")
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
                && active.condition.as_str() == "ww.condition.conjunctivia"
        }));
        assert_eq!(
            state.character.as_ref().unwrap().spellcasting.slots[&1].current,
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
            "ww.condition.conjunctivia"
        );
        assert!(cast.applications.iter().any(|application| matches!(
            application,
            storyforge_core::SpellEffectApplication::ConditionCureResolved {
                condition: Some(condition),
                ..
            } if condition.as_str() == "ww.condition.conjunctivia"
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
                "Restore twice the casting ability modifier hit points; target must have at most 50% of max HP"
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
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 61,
            magical_resistance: false,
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
            kind: storyforge_core::DuelCreatureKind::Beast,
            distance_feet: 60,
            magical_resistance: false,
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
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
        setup.opponent = Some(storyforge_core::DuelOpponent {
            visible: true,
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 30,
            magical_resistance: false,
        });
        setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new("core.ability.dexterity").unwrap(), 127);
        state.combat = Some(CombatState::from_setup(setup));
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
            [storyforge_core::SpellEffectApplication::SavingThrow {
                success: true,
                effects,
                ..
            }] if matches!(effects.as_slice(),
                [storyforge_core::SpellEffectApplication::Damage { half_damage: true, .. }])
        ));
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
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
        assert!(spell_entry.description.contains("Prone is not modeled"));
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
            65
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 0,
            magical_resistance: false,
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
                        }
                    ])
            ),
            "unexpected Flipendo failure effects: {:#?}",
            cast.applications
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
            15
        );
        fs::remove_dir_all(save_dir).unwrap();
    }

    #[test]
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 120,
            magical_resistance: false,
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
                .contains("Ritual casting, prone, and flat-surface collapse are not modeled")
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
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
                .contains("speed halving is not modeled")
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
            kind: storyforge_core::DuelCreatureKind::Living,
            distance_feet: 60,
            magical_resistance: false,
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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
        assert_eq!(upgraded.ruleset_version, "1.4-storyforge.46");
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

        assert_eq!(previous.ruleset_version, "1.4-storyforge.46");
        let character = previous.payload.game.character.unwrap();
        let intus_sunt = ContentId::new("ww.spell.intus-sunt").unwrap();
        assert!(character.spellcasting.known_spells.contains(&anapneo));
        assert!(!character.spellcasting.bonus_spells.contains(&anapneo));
        assert!(character.spellcasting.known_spells.contains(&intus_sunt));
        assert_eq!(character.spellcasting.bonus_spells, [intus_sunt]);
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
            let previous =
                super::previous_srd_fingerprint(current_id.as_str(), &campaign.ruleset).unwrap();
            let previous_campaign = campaign.fingerprint_with_ruleset(previous);
            let mut state = GameState::new(campaign.manifest.entry_scene.clone());
            let mut character = CharacterAggregate::new(current_id.clone(), previous.to_owned());
            character.experience = 123;
            state.character = Some(character);
            let mut envelope = save_envelope(state, &previous_campaign);
            envelope.ruleset_id = current_id.to_string();
            envelope.ruleset_version = "0.1.0".to_owned();
            envelope.ruleset_fingerprint = previous.to_owned();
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
            enemy_damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: Vec::new(),
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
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
        });
        let mut old = save_envelope(game, "matching-content-fingerprint");
        old.schema_version = SCHEMA_EIGHT_SAVE_SCHEMA_VERSION;
        let text = ron::ser::to_string(&old).expect("schema-8 save should serialize");
        let legacy_text = text.replacen(
            ",resources:{},spell_slots:{},temporary_spell_slots:{}",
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
            enemy_damage: DiceRollRequest {
                label: "dummy hit".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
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
}
