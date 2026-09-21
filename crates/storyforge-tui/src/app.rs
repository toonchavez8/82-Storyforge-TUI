use std::{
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
    CharacterAggregate, CharacterChoiceKind, CharacterCreationState, CombatAction, ContentId,
    CreationCatalog as CoreCreationCatalog, CreationCommand, CreationEvent, CreationStage,
    CreationStepDefinition, CreationStepKind, DiceRoll, GameCommand, GameEngine, GameEvent,
    GameState, PlayerCharacter, RulePredicate, RulesetCatalog, SceneChoiceSelection,
    ability_adjustment_grants, apply_creation_events, complete_character,
    complete_configured_character, handle_creation_command_with_catalog, scene_condition_matches,
};

/// Number of columns used for the temporary inventory grid.
///
/// This is a UI constant, not gameplay state. It will eventually be computed
/// from the rendered inventory panel width.
const INVENTORY_COLUMNS: usize = 2;

/// Current on-disk save schema.
const SAVE_SCHEMA_VERSION: u32 = 2;
const PREVIOUS_SAVE_SCHEMA_VERSION: u32 = 1;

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

    /// Placeholder inventory items for the sidebar.
    ///
    /// This will be replaced by the real inventory from `storyforge-core` once
    /// character and item systems exist.
    pub(crate) inventory_items: Vec<String>,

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

fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name(".storyforge-save.ron.bak")
}

fn temp_path(path: &Path) -> PathBuf {
    path.with_file_name(".storyforge-save.ron.tmp")
}

/// Converts the old unversioned Phase 1 file into the current envelope.
fn decode_save(
    text: &str,
    campaign_id: &str,
    content_fingerprint: &str,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
) -> Result<(SaveEnvelope, bool)> {
    if let Ok(mut envelope) = ron::from_str::<SaveEnvelope>(text) {
        if envelope.schema_version != SAVE_SCHEMA_VERSION
            && envelope.schema_version != PREVIOUS_SAVE_SCHEMA_VERSION
        {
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
        if envelope.schema_version == PREVIOUS_SAVE_SCHEMA_VERSION {
            envelope.schema_version = SAVE_SCHEMA_VERSION;
            ruleset_id.clone_into(&mut envelope.ruleset_id);
            ruleset_version.clone_into(&mut envelope.ruleset_version);
            ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
            content_fingerprint.clone_into(&mut envelope.content_fingerprint);
            return Ok((envelope, true));
        }
        if envelope.ruleset_id.is_empty() {
            ruleset_id.clone_into(&mut envelope.ruleset_id);
        }
        if envelope.ruleset_version.is_empty() {
            ruleset_version.clone_into(&mut envelope.ruleset_version);
        }
        if envelope.ruleset_fingerprint.is_empty() {
            ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
        }
        if envelope.ruleset_id != ruleset_id {
            return Err(color_eyre::eyre::eyre!(
                "save belongs to ruleset `{}`",
                envelope.ruleset_id
            ));
        }
        if envelope.ruleset_fingerprint != ruleset_fingerprint {
            return Err(color_eyre::eyre::eyre!(
                "save ruleset fingerprint does not match the loaded ruleset"
            ));
        }
        if envelope.content_fingerprint.is_empty() {
            content_fingerprint.clone_into(&mut envelope.content_fingerprint);
            return Ok((envelope, true));
        }
        if envelope.content_fingerprint != content_fingerprint {
            return Err(color_eyre::eyre::eyre!(
                "save content fingerprint does not match the loaded campaign"
            ));
        }
        return Ok((envelope, false));
    }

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
    let path = save_path(campaign);
    let backup = backup_path(&path);
    let campaign_id = campaign.manifest.id.clone();
    let content_fingerprint = campaign.fingerprint.clone();
    let ruleset_id = campaign.ruleset.manifest.id.to_string();
    let ruleset_version = campaign.ruleset.manifest.version.clone();
    let ruleset_fingerprint = campaign.ruleset.fingerprint.clone();

    if path.exists() {
        match read_save(
            &path,
            &campaign_id,
            &content_fingerprint,
            &ruleset_id,
            &ruleset_version,
            &ruleset_fingerprint,
        ) {
            Ok((envelope, migrated)) => {
                return Ok(LoadedSave {
                    envelope: Some(envelope),
                    notice: None,
                    needs_rewrite: migrated,
                });
            }
            Err(primary_error) if backup.exists() => {
                if let Ok((envelope, _)) = read_save(
                    &backup,
                    &campaign_id,
                    &content_fingerprint,
                    &ruleset_id,
                    &ruleset_version,
                    &ruleset_fingerprint,
                ) {
                    fs::copy(&backup, &path)?;
                    return Ok(LoadedSave {
                        envelope: Some(envelope),
                        notice: Some(format!(
                            "Primary save was damaged; restored the backup ({primary_error})."
                        )),
                        needs_rewrite: true,
                    });
                }
                let archived = archive_save(&path);
                let _ = archive_save(&backup);
                return Ok(LoadedSave {
                    envelope: None,
                    notice: Some(format!(
                        "Save and backup were unreadable; the primary was moved to {} ({primary_error}).",
                        archived.map_or_else(
                            || "recovery storage".to_owned(),
                            |path| path.display().to_string()
                        )
                    )),
                    needs_rewrite: false,
                });
            }
            Err(primary_error) => {
                let archived = archive_save(&path);
                return Ok(LoadedSave {
                    envelope: None,
                    notice: Some(format!(
                        "Save could not be read and was moved to {} ({primary_error}).",
                        archived.map_or_else(
                            || "recovery storage".to_owned(),
                            |path| path.display().to_string()
                        )
                    )),
                    needs_rewrite: false,
                });
            }
        }
    }

    if backup.exists() {
        if let Ok((envelope, _)) = read_save(
            &backup,
            &campaign_id,
            &content_fingerprint,
            &ruleset_id,
            &ruleset_version,
            &ruleset_fingerprint,
        ) {
            fs::copy(&backup, &path)?;
            return Ok(LoadedSave {
                envelope: Some(envelope),
                notice: Some("Primary save was missing; restored the backup.".to_owned()),
                needs_rewrite: true,
            });
        }
        let _ = archive_save(&backup);
    }

    Ok(LoadedSave {
        envelope: None,
        notice: None,
        needs_rewrite: false,
    })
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

            // Inventory starts closed with a small dummy list so the sidebar
            // can be rendered and navigated before real items exist.
            inventory_open: false,
            character_open: false,
            inventory_selected: 0,
            inventory_items: vec![
                "Wand".to_owned(),
                "Spellbook".to_owned(),
                "Potion".to_owned(),
                "Robe".to_owned(),
                "Key".to_owned(),
                "Scroll".to_owned(),
            ],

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
        let state = save.as_ref().map_or_else(
            || GameState::new(campaign.manifest.entry_scene.clone()),
            |save| save.payload.game.clone(),
        );
        let has_character = save
            .as_ref()
            .and_then(|save| save.payload.game.player_character.as_ref())
            .is_some();

        let dice_history = save
            .as_ref()
            .map_or_else(Vec::new, |save| save.payload.dice_log.clone());
        let mut app = Self {
            engine: GameEngine::new(state, 42),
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

    /// Moves the inventory selection up one row, clamping at the top.
    fn move_inventory_up(&mut self) {
        self.inventory_selected = self.inventory_selected.saturating_sub(INVENTORY_COLUMNS);
    }

    /// Moves the inventory selection down one row, clamping at the last item.
    fn move_inventory_down(&mut self) {
        let max_index = self.inventory_items.len().saturating_sub(1);
        self.inventory_selected = self
            .inventory_selected
            .saturating_add(INVENTORY_COLUMNS)
            .min(max_index);
    }

    /// Moves the inventory selection left one slot, clamping at the first item.
    fn move_inventory_left(&mut self) {
        self.inventory_selected = self.inventory_selected.saturating_sub(1);
    }

    /// Moves the inventory selection right one slot, clamping at the last item.
    fn move_inventory_right(&mut self) {
        let max_index = self.inventory_items.len().saturating_sub(1);
        self.inventory_selected = (self.inventory_selected + 1).min(max_index);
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

            UiAction::AdvanceJourney => self.dispatch_world_command(GameCommand::AdvanceJourney),

            UiAction::Rest => self.dispatch_world_command(GameCommand::Rest),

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

            UiAction::Back if self.screen != Screen::Story => {
                self.screen = Screen::Story;
            }

            UiAction::Back | UiAction::Quit => {
                self.should_quit = true;
            }

            UiAction::MoveUp if self.screen == Screen::Creation => self.move_creation_selection(-1),
            UiAction::MoveDown if self.screen == Screen::Creation => {
                self.move_creation_selection(1);
            }

            UiAction::MoveUp if self.screen == Screen::Map => self.move_world_route(-1),
            UiAction::MoveDown if self.screen == Screen::Map => self.move_world_route(1),

            // Inventory grid movement has priority when the inventory panel is focused.
            UiAction::MoveUp if self.focus == Focus::Inventory => self.move_inventory_up(),
            UiAction::MoveDown if self.focus == Focus::Inventory => self.move_inventory_down(),
            UiAction::MoveLeft if self.focus == Focus::Inventory => self.move_inventory_left(),
            UiAction::MoveRight if self.focus == Focus::Inventory => self.move_inventory_right(),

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
            UiAction::Confirm | UiAction::None => {}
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
                            option
                                .prerequisites
                                .iter()
                                .all(|predicate| self.creation_predicate_matches(predicate))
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
        (self.creation.stage == CreationStage::Configured)
            .then_some(())
            .and(self.campaign.as_ref())
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .creation_steps
                    .get(self.creation.configured_step)
            })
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

    fn creation_predicate_matches(&self, predicate: &RulePredicate) -> bool {
        match predicate {
            RulePredicate::HasOption(option) => self
                .creation
                .draft
                .selections
                .values()
                .any(|selected| selected.contains(option)),
            RulePredicate::MinimumAbility { ability, score } => self
                .creation
                .draft
                .ability_scores
                .as_ref()
                .and_then(|scores| match ability.as_str() {
                    "core.ability.strength" => Some(scores.strength),
                    "core.ability.dexterity" => Some(scores.dexterity),
                    "core.ability.constitution" => Some(scores.constitution),
                    "core.ability.intelligence" => Some(scores.intelligence),
                    "core.ability.wisdom" => Some(scores.wisdom),
                    "core.ability.charisma" => Some(scores.charisma),
                    _ => None,
                })
                .is_some_and(|value| i16::from(value) >= *score),
            RulePredicate::MinimumLevel(level) => *level <= 1,
            RulePredicate::All(predicates) => predicates
                .iter()
                .all(|predicate| self.creation_predicate_matches(predicate)),
            RulePredicate::Any(predicates) => predicates
                .iter()
                .any(|predicate| self.creation_predicate_matches(predicate)),
            RulePredicate::Not(predicate) => !self.creation_predicate_matches(predicate),
            RulePredicate::HasFeature(_) => false,
        }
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
            if let GameEvent::DiceRolled { roll } = event {
                self.dice_tray.record((**roll).clone());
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
        time::{SystemTime, UNIX_EPOCH},
    };

    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    use storyforge_core::{
        ContentId, DiceGroup, DiceRollRequest, GameCommand, GameEngine, GameState, RollMode,
    };

    use super::{
        App, CharacterCreationState, Focus, PREVIOUS_SAVE_SCHEMA_VERSION, SAVE_SCHEMA_VERSION,
        SaveEnvelope, SavePayload, SaveSlot, Screen, archive_save, backup_path, decode_save,
        read_save, recoverable_write, temp_path,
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
        assert!(app.creation_log.is_empty());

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
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("test clock should be after the epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("storyforge-save-test-{nonce}"));
        fs::create_dir_all(&path).expect("test save directory should be creatable");
        path
    }

    fn save_envelope(game: GameState, fingerprint: &str) -> SaveEnvelope {
        SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            campaign_id: "academy-demo".to_owned(),
            ruleset_id: "storyforge.wands-wizards".to_owned(),
            ruleset_version: "1.4-storyforge.1".to_owned(),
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
            "1.4-storyforge.1",
            "ruleset-fingerprint",
        )
        .expect("legacy save should migrate");

        assert!(migrated);
        assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
        assert_eq!(envelope.campaign_id, "academy-demo");
        assert_eq!(envelope.payload.creation.candidate_seed, 7);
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
            "1.4-storyforge.1",
            "ruleset-fingerprint",
        )
        .expect_err("changed content should reject the save");

        assert!(error.to_string().contains("fingerprint"));
    }

    #[test]
    fn previous_versioned_save_migrates_ruleset_metadata() {
        let scene = ContentId::new("academy.scene.arrival").expect("valid test scene ID");
        let mut old = save_envelope(GameState::new(scene), "old-campaign-fingerprint");
        old.schema_version = PREVIOUS_SAVE_SCHEMA_VERSION;
        old.ruleset_id.clear();
        old.ruleset_version.clear();
        old.ruleset_fingerprint.clear();
        let text = ron::ser::to_string(&old).expect("old save should serialize");

        let (envelope, migrated) = decode_save(
            &text,
            "academy-demo",
            "current-campaign-fingerprint",
            "storyforge.wands-wizards",
            "1.4-storyforge.1",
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
            "1.4-storyforge.1",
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
