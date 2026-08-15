use std::{io, path::Path};

use color_eyre::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::DefaultTerminal;
use storyforge_content::{
    CreationOptionDefinition, LoadedCampaign, SceneDefinition, load_campaign, validate_campaign,
};

use crate::{action::UiAction, theme::Theme, theme::ThemeId, ui};
use storyforge_core::{
    CastingStyle, CharacterCreationState, ContentId, CreationCommand, CreationEvent, CreationStage,
    GameCommand, GameEngine, GameState, apply_creation_events, handle_creation_command,
};

/// Number of columns used for the temporary inventory grid.
///
/// This is a UI constant, not gameplay state. It will eventually be computed
/// from the rendered inventory panel width.
const INVENTORY_COLUMNS: usize = 2;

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

    /// Current spell-slot count for spell levels 1 through 9.
    pub(crate) spell_slots_current: [u8; 9],

    /// Maximum spell-slot count for spell levels 1 through 9.
    pub(crate) spell_slots_max: [u8; 9],

    /// Temporary spell-slot count for spell levels 1 through 9.
    pub(crate) spell_slots_temp: [u8; 9],

    /// Current and maximum sorcery points.
    ///
    /// A value of `None` indicates the character does not have the Sorcery
    /// Points feature, so the UI hides that row completely.
    pub(crate) sorcery_points: Option<(u8, u8)>,

    /// Whether the inventory sidebar is open.
    pub(crate) inventory_open: bool,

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
}

/// Top-level screens the player can navigate between.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// Interactive story view.
    #[default]
    Story,

    /// Character sheet.
    Character,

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

            // Start in the Lion theme so the first screen has a distinct house
            // palette. Snapshots and tests that do not care about the house can
            // use `Theme::default()`.
            theme_id: ThemeId::Lion,
            theme: Theme::for_id(ThemeId::Lion),

            // Demo spell resources so the spell panel has meaningful data while
            // the real character system is still under development.
            spell_slots_current: [3, 2, 0, 0, 0, 0, 0, 0, 0],
            spell_slots_max: [4, 2, 0, 0, 0, 0, 0, 0, 0],
            spell_slots_temp: [0; 9],

            // Demo sorcery points for layout testing.
            sorcery_points: Some((3, 3)),

            // Inventory starts closed with a small dummy list so the sidebar
            // can be rendered and navigated before real items exist.
            inventory_open: false,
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
            creation: CharacterCreationState::new(19),
            creation_selected: 0,
            creation_details_open: false,
            identity_field: IdentityField::default(),
            creation_message: None,
            pronoun_selected: 0,
            creation_log: vec!["The blank page waits for a name.".to_owned()],
        }
    }
}

impl App {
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

        let state = GameState::new(campaign.manifest.entry_scene.clone());

        Ok(Self {
            engine: GameEngine::new(state, 42),
            campaign: Some(campaign),
            ..Self::default()
        })
    }

    /// Returns the scene definition that matches the engine's active scene.
    #[must_use]
    pub(crate) fn active_scene(&self) -> Option<&SceneDefinition> {
        self.campaign
            .as_ref()
            .and_then(|campaign| campaign.scene(&self.engine.state().active_scene))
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
        while !self.should_quit {
            // Draw the entire UI using the current application state.
            terminal.draw(|frame| ui::render(frame, &self))?;

            // Wait for the next terminal event.
            self.handle_event(&event::read()?);
        }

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
        if self.screen == Screen::Creation && self.creation.stage == CreationStage::Identity {
            match self.identity_field {
                IdentityField::Name => match key.code {
                    KeyCode::Char(character) if character != 'q' => {
                        if self.creation.draft.name.chars().count() < 32 {
                            self.creation.draft.name.push(character);
                        }
                        return;
                    }
                    KeyCode::Backspace => {
                        self.creation.draft.name.pop();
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
    fn update(&mut self, action: UiAction) {
        match action {
            UiAction::OpenCharacter => self.screen = Screen::Character,

            UiAction::OpenJournal if self.screen == Screen::Creation => {
                self.screen = Screen::Creation;
            }
            UiAction::OpenJournal => self.screen = Screen::Journal,

            UiAction::OpenMap => self.screen = Screen::Map,

            UiAction::OpenHelp => self.screen = Screen::Help,

            UiAction::NextTheme => {
                self.theme_id = self.theme_id.next();
                self.theme = Theme::for_id(self.theme_id);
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

            // Inventory grid movement has priority when the inventory panel is focused.
            UiAction::MoveUp if self.focus == Focus::Inventory => self.move_inventory_up(),
            UiAction::MoveDown if self.focus == Focus::Inventory => self.move_inventory_down(),
            UiAction::MoveLeft if self.focus == Focus::Inventory => self.move_inventory_left(),
            UiAction::MoveRight if self.focus == Focus::Inventory => self.move_inventory_right(),

            // When the Actions panel is focused on the Story screen, up/down
            // dispatch the engine choice-selection commands.
            UiAction::MoveUp if self.focus == Focus::Actions && self.screen == Screen::Story => {
                self.engine.dispatch(GameCommand::SelectPreviousChoice {
                    choice_count: self.visible_choice_count(),
                });
            }
            UiAction::MoveDown if self.focus == Focus::Actions && self.screen == Screen::Story => {
                self.engine.dispatch(GameCommand::SelectNextChoice {
                    choice_count: self.visible_choice_count(),
                });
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
                self.creation_details_open = !self.creation_details_open;
            }

            UiAction::ToggleInventory => {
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
        let Some(catalog) = self.campaign.as_ref().map(|campaign| &campaign.creation) else {
            return Vec::new();
        };
        match self.creation.stage {
            CreationStage::Background => catalog
                .backgrounds
                .iter()
                .chain(&catalog.traits)
                .cloned()
                .collect(),
            CreationStage::CastingStyle => catalog
                .casting_styles
                .iter()
                .chain(&catalog.study_interests)
                .cloned()
                .collect(),
            CreationStage::MarketArrival => catalog.affiliations.clone(),
            CreationStage::EquipmentShop => catalog.equipment_packages.clone(),
            CreationStage::CompanionShop => catalog.companions.clone(),
            CreationStage::WandShop => {
                if self.creation.wand_candidates.is_empty() {
                    catalog.wands.clone()
                } else {
                    catalog
                        .wands
                        .iter()
                        .filter(|wand| self.creation.wand_candidates.contains(&wand.id))
                        .cloned()
                        .collect()
                }
            }
            CreationStage::Identity | CreationStage::Review | CreationStage::Complete => Vec::new(),
        }
    }

    /// Turns accepted creation events into compact narrative progress notes.
    fn creation_event_line(event: &CreationEvent) -> Option<&'static str> {
        match event {
            CreationEvent::NameSet { .. } => Some("A name settles onto the page."),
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
            CreationEvent::StageAdvanced { stage } => match stage {
                CreationStage::Background => Some("The first choices are waiting."),
                CreationStage::CastingStyle => {
                    Some("Your past is set. Now find your approach to magic.")
                }
                CreationStage::MarketArrival => Some("Lantern Row opens its lamps."),
                CreationStage::EquipmentShop => Some("The shops have their doors open."),
                CreationStage::CompanionShop => Some("Something living is waiting to meet you."),
                CreationStage::WandShop => {
                    Some("The quiet bough keeps its best drawers for this moment.")
                }
                CreationStage::Review => Some("Your choices are gathered for review."),
                CreationStage::Complete => Some("The academy has a place for you."),
                CreationStage::Identity => None,
            },
            CreationEvent::CharacterCreated => {
                Some("Your character is ready. The opening scene begins.")
            }
            CreationEvent::StageReverted { .. }
            | CreationEvent::CreationConfirmed
            | CreationEvent::CreationRejected { .. } => None,
        }
    }

    /// Records command events, applies them, and preserves rejection text for the UI.
    #[allow(clippy::needless_pass_by_value)]
    fn dispatch_creation(&mut self, command: CreationCommand) -> bool {
        let events = handle_creation_command(&self.creation, &command);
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

    /// Advances to the next stage after a completed selection and resets its cursor.
    fn advance_creation(&mut self) {
        self.dispatch_creation(CreationCommand::AdvanceStage);
        self.creation_selected = 0;
        self.creation_details_open = false;
    }

    /// Generates a stable three-wand trial only when the saved draft has none.
    fn ensure_wand_candidates(&mut self) {
        if !self.creation.wand_candidates.is_empty() {
            return;
        }
        let Some(catalog) = self.campaign.as_ref().map(|campaign| &campaign.creation) else {
            return;
        };
        let count = catalog.wands.len().min(3);
        if count == 0 {
            return;
        }
        let start =
            usize::try_from(self.creation.candidate_seed % catalog.wands.len() as u64).unwrap_or(0);
        let candidates = (0..count)
            .map(|offset| {
                catalog.wands[(start + offset) % catalog.wands.len()]
                    .id
                    .clone()
            })
            .collect();
        self.dispatch_creation(CreationCommand::RegisterWandCandidates { candidates });
    }

    /// Applies Enter to the active creation control without duplicating core rules.
    #[allow(clippy::too_many_lines)]
    fn confirm_creation(&mut self) {
        match self.creation.stage {
            CreationStage::Identity => {
                let name_ok = self.dispatch_creation(CreationCommand::SetName {
                    name: self.creation.draft.name.clone(),
                });
                let name_message = self.creation_message.clone();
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
                let background_count = self
                    .campaign
                    .as_ref()
                    .map_or(0, |campaign| campaign.creation.backgrounds.len());
                if self.creation_selected < background_count {
                    self.dispatch_creation(CreationCommand::ChooseBackground {
                        background: option.id,
                    });
                } else if self.creation.draft.traits.contains(&option.id) {
                    self.dispatch_creation(CreationCommand::RemoveTrait {
                        trait_id: option.id,
                    });
                } else {
                    self.dispatch_creation(CreationCommand::AddTrait {
                        trait_id: option.id,
                    });
                }
                if self.creation.draft.background.is_some() && self.creation.draft.traits.len() == 2
                {
                    self.advance_creation();
                }
            }
            CreationStage::CastingStyle => {
                let styles = [
                    CastingStyle::Willpower,
                    CastingStyle::Technique,
                    CastingStyle::Intellect,
                ];
                if self.creation_selected < styles.len() {
                    if self.dispatch_creation(CreationCommand::ChooseCastingStyle {
                        style: styles[self.creation_selected],
                    }) {
                        // Put the cursor on the first study option so Enter has a visible next step.
                        self.creation_selected = styles.len();
                    }
                } else if let Some(option) =
                    self.creation_options().get(self.creation_selected).cloned()
                {
                    self.dispatch_creation(CreationCommand::ChooseStudyInterest {
                        interest: option.id,
                    });
                }
                if self.creation.draft.casting_style.is_some()
                    && self.creation.draft.study_interest.is_some()
                {
                    self.advance_creation();
                }
            }
            CreationStage::MarketArrival => {
                if let Some(option) = self.creation_options().get(self.creation_selected).cloned() {
                    self.dispatch_creation(CreationCommand::ChooseAffiliation {
                        affiliation: option.id,
                    });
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
            CreationStage::Review => {
                if self.dispatch_creation(CreationCommand::ConfirmCharacter)
                    && self.creation.stage == CreationStage::Complete
                {
                    self.screen = Screen::Story;
                }
            }
            CreationStage::Complete => {}
        }
    }

    /// Moves a creation-list cursor while keeping it within its current data set.
    fn move_creation_selection(&mut self, direction: isize) {
        self.ensure_wand_candidates();
        let count = self.creation_options().len();
        if count == 0 {
            return;
        }
        self.creation_selected = self
            .creation_selected
            .saturating_add_signed(direction)
            .min(count - 1);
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
        self.active_scene().map_or(0, |scene| scene.choices.len())
    }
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
    use std::path::Path;

    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};

    use super::{App, Focus, Screen};
    use crate::theme::{Theme, ThemeId};

    #[test]
    fn q_should_request_quit() {
        let mut app = App::default();

        let key = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);

        app.handle_event(&Event::Key(key));

        assert!(app.should_quit);
    }

    #[test]
    fn down_on_story_should_dispatch_to_the_engine() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let pack = manifest_dir.join("../../campaigns/academy-demo");
        let mut app = App::load_pack(&pack).expect("demo campaign should load");
        app.screen = Screen::Story;
        app.select_focus(Focus::Actions);
        app.update(crate::action::UiAction::MoveDown);

        assert_eq!(app.engine.state().selected_choice, 1);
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
