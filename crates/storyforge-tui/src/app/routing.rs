//! Routes UI actions to the active screen and workflow.

use super::{
    App, CampaignLaunchMode, CreationCommand, CreationStepKind, Focus, GameCommand, GameEvent,
    LevelUpMode, QuestSchoolCommand, Screen, ShopMode, StartMenuPage, Theme, UiAction,
    WAIT_DURATIONS,
};

impl App {
    /// Applies a semantic UI action to the application state.
    ///
    /// All application navigation flows through this method, giving the project
    /// a single location responsible for mutating UI state.
    #[expect(
        clippy::too_many_lines,
        reason = "centralized UI action routing keeps the keyboard contract auditable"
    )]
    pub(in crate::app) fn update(&mut self, action: UiAction) {
        if self.pending_inspiration.is_some() {
            self.resolve_inspiration_action(action);
            return;
        }
        if self.pending_combat_foresight.is_some()
            && !matches!(
                action,
                UiAction::Confirm | UiAction::UseForesight(_) | UiAction::UseOpponentForesight(_)
            )
        {
            self.pending_combat_foresight = None;
            self.creation_message = None;
            if action == UiAction::Back {
                return;
            }
        }
        if self.pending_combat_action.is_some() && action != UiAction::Confirm {
            self.pending_combat_action = None;
            self.creation_message = None;
            if action == UiAction::Back {
                return;
            }
        }
        if self.screen == Screen::Inventory
            && let Some(item) = self.identification_pending
        {
            match action {
                UiAction::Back => {
                    self.identification_pending = None;
                    self.creation_message = None;
                }
                UiAction::MoveLeft => {
                    self.identification_slot = self.identification_slot.saturating_sub(1).max(1);
                    self.creation_message = None;
                }
                UiAction::MoveRight => {
                    self.identification_slot = self.identification_slot.saturating_add(1).min(9);
                    self.creation_message = None;
                }
                UiAction::Confirm => self.confirm_magic_item_identification(item),
                _ => {}
            }
            return;
        }
        if self.screen == Screen::Ciphers && self.cipher_editing.is_some() {
            match action {
                UiAction::Confirm => self.confirm_cipher(),
                UiAction::Back => {
                    self.cipher_editing = None;
                    self.cipher_input.clear();
                    self.cipher_title.clear();
                    self.creation_message = None;
                }
                _ => {}
            }
            return;
        }
        if self.screen == Screen::LongRest {
            self.update_long_rest(action);
            return;
        }
        if self.screen == Screen::ShortRest {
            self.update_short_rest(action);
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

            UiAction::OpenCohorts
                if matches!(self.screen, Screen::Story | Screen::Map | Screen::School) =>
            {
                self.screen = Screen::Cohorts;
                self.scroll.story = 0;
                self.select_focus(Focus::Story);
            }

            UiAction::OpenRelationships if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Relationships;
                self.relationship_selected = 0;
                self.scroll.story = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenFactions if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Factions;
                self.faction_selected = 0;
                self.faction_action_selected = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }
            UiAction::OpenRegions if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Regions;
                self.region_selected = 0;
                self.scroll.story = 0;
                self.creation_message = None;
            }

            UiAction::OpenCompanions if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Companions;
                self.companion_selected = 0;
                self.companion_action_selected = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }
            UiAction::OpenCompanionPlanner
                if matches!(
                    self.screen,
                    Screen::Story | Screen::Map | Screen::Companions
                ) =>
            {
                self.screen = Screen::CompanionPlanner;
                self.companion_world_selected = 0;
                self.scroll.story = 0;
                self.creation_message = None;
            }
            UiAction::OpenCampaign if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Campaign;
                self.campaign_progress_selected = 0;
                self.scroll.story = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }
            UiAction::OpenInvestigations if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Investigations;
                self.secret_selected = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenSchool if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::School;
                self.school_selected = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenPlanner if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Planner;
                self.scroll.story = 0;
                self.select_focus(Focus::Story);
            }

            UiAction::OpenResources if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Resources;
                self.resource_selected = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenPuzzles if matches!(self.screen, Screen::Story | Screen::Map) => {
                self.screen = Screen::Puzzles;
                self.scroll.story = 0;
                self.puzzle_selected = 0;
                self.puzzle_action_selected = 0;
                self.puzzle_draft.clear();
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::OpenExams
                if matches!(self.screen, Screen::Story | Screen::Map | Screen::School) =>
            {
                self.screen = Screen::Exams;
                self.exam_selected = 0;
                self.exam_action_selected = 0;
                self.scroll.story = 0;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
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

            UiAction::OpenCiphers if self.screen == Screen::Story => {
                self.open_ciphers();
            }
            UiAction::OpenMetamorphMagic if self.screen == Screen::Story => {
                self.open_metamorph_magic();
            }
            UiAction::OpenConditionAppearance if self.screen == Screen::Story => {
                self.open_condition_appearance();
            }
            UiAction::OpenDeferredRecipes if self.screen == Screen::Story => {
                self.open_deferred_recipes();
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
                self.spellbook_cast_ritual = false;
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

            UiAction::CastRitual if self.screen == Screen::Spellbook => {
                self.begin_spellbook_ritual_cast();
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
                self.crafting_deconstruction = false;
                self.deconstruction_slot = 1;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::AdvanceJourney | UiAction::Rest | UiAction::ShortRest
                if self.screen == Screen::LevelUp => {}

            UiAction::AdvanceJourney => self.dispatch_world_command(GameCommand::AdvanceJourney),

            UiAction::Wait if self.screen == Screen::Map => {
                self.screen = Screen::Wait;
                self.wait_selected = 3;
                self.wait_custom_minutes = None;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
            }

            UiAction::Rest if self.screen == Screen::Spellbook && self.spellbook_cast_pending => {
                self.cycle_spellbook_resistant_spell_increase();
            }

            UiAction::Rest => self.begin_long_rest(),

            UiAction::ShortRest => self.begin_short_rest(),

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
                self.spellbook_cast_ritual = false;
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
                            || combat.pending_condition_resistance.is_some()
                            || !combat.pending_hazard_resistances.is_empty()
                    }) =>
            {
                let pending_spell = self
                    .engine
                    .state()
                    .combat
                    .as_ref()
                    .is_some_and(|combat| combat.pending_enemy_spell.is_some());
                let pending_condition = self.engine.state().combat.as_ref().is_some_and(|combat| {
                    combat.pending_condition_resistance.is_some()
                        || !combat.pending_hazard_resistances.is_empty()
                });
                let events = self.dispatch_combat_reaction(GameCommand::DeclineCombatReaction);
                if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
                    self.creation_message = Some("The reaction could not be declined.".to_owned());
                    return;
                }
                self.record_game_rolls(&events);
                self.sync_character_from_engine();
                self.creation_message = Some(if pending_spell {
                    "The opponent's spell resolves.".to_owned()
                } else if pending_condition {
                    "You let the condition remain.".to_owned()
                } else {
                    "You take the hit.".to_owned()
                });
                if let Err(error) = self.persist_save() {
                    self.creation_message =
                        Some(format!("The attack resolved, but the save failed: {error}"));
                }
            }

            UiAction::Back if self.screen == Screen::Wait => {
                self.screen = Screen::Map;
                self.wait_custom_minutes = None;
                self.creation_message = None;
                self.select_focus(Focus::Actions);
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
            UiAction::MoveLeft | UiAction::MoveRight
                if self.screen == Screen::Crafting && self.crafting_deconstruction =>
            {
                if action == UiAction::MoveLeft {
                    self.deconstruction_slot = self.deconstruction_slot.saturating_sub(1).max(1);
                } else {
                    self.deconstruction_slot = self.deconstruction_slot.saturating_add(1).min(9);
                }
                self.creation_message = None;
            }
            UiAction::MoveLeft
                if self.screen == Screen::Crafting
                    && self.focus == Focus::Actions
                    && self
                        .known_crafting_recipes()
                        .get(self.crafting_selected)
                        .is_some_and(|recipe| recipe.ingredient_quality.is_some()) =>
            {
                self.cycle_crafting_ingredient_quality(-1);
            }
            UiAction::MoveRight
                if self.screen == Screen::Crafting
                    && self.focus == Focus::Actions
                    && self
                        .known_crafting_recipes()
                        .get(self.crafting_selected)
                        .is_some_and(|recipe| recipe.ingredient_quality.is_some()) =>
            {
                self.cycle_crafting_ingredient_quality(1);
            }

            UiAction::MoveUp if self.screen == Screen::Map => self.move_world_route(-1),
            UiAction::MoveUp if self.screen == Screen::Relationships => {
                self.relationship_selected = self.relationship_selected.saturating_sub(1);
                self.scroll.story = 0;
                self.creation_message = None;
            }
            UiAction::MoveUp if self.screen == Screen::Regions => {
                self.region_selected = self.region_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Regions => {
                self.region_selected =
                    (self.region_selected + 1).min(self.regional_options().len().saturating_sub(1));
            }
            UiAction::MoveUp if self.screen == Screen::CompanionPlanner => {
                self.companion_world_selected = self.companion_world_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::CompanionPlanner => {
                self.companion_world_selected = (self.companion_world_selected + 1)
                    .min(self.companion_world_options().len().saturating_sub(1));
            }
            UiAction::MoveLeft | UiAction::MoveRight if self.screen == Screen::Factions => {
                let count = self.engine.social_rules().factions.factions().count();
                if count > 0 {
                    self.faction_selected = if action == UiAction::MoveLeft {
                        (self.faction_selected + count - 1) % count
                    } else {
                        (self.faction_selected + 1) % count
                    };
                }
                self.faction_action_selected = 0;
                self.scroll.story = 0;
                self.creation_message = None;
            }
            UiAction::MoveUp if self.screen == Screen::Factions => {
                self.faction_action_selected = self.faction_action_selected.saturating_sub(1);
            }
            UiAction::MoveUp if self.screen == Screen::Investigations => {
                self.secret_selected = self.secret_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Investigations => {
                self.secret_selected = (self.secret_selected + 1)
                    .min(self.investigation_sources().len().saturating_sub(1));
            }
            UiAction::FocusNext if self.screen == Screen::Investigations => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }
            UiAction::FocusPrevious if self.screen == Screen::Investigations => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::MoveLeft | UiAction::MoveRight if self.screen == Screen::Companions => {
                let count = self.visible_companions().len();
                if count > 0 {
                    self.companion_selected = if action == UiAction::MoveLeft {
                        (self.companion_selected + count - 1) % count
                    } else {
                        (self.companion_selected + 1) % count
                    };
                }
                self.companion_action_selected = 0;
                self.creation_message = None;
            }
            UiAction::MoveUp if self.screen == Screen::Companions => {
                self.companion_action_selected = self.companion_action_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Companions => {
                self.companion_action_selected = (self.companion_action_selected + 1)
                    .min(self.companion_options().len().saturating_sub(1));
            }
            UiAction::MoveUp if self.screen == Screen::Campaign => {
                self.campaign_progress_selected = self.campaign_progress_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Campaign => {
                self.campaign_progress_selected = (self.campaign_progress_selected + 1)
                    .min(self.campaign_options().len().saturating_sub(1));
            }
            UiAction::MoveDown if self.screen == Screen::Factions => {
                self.faction_action_selected = (self.faction_action_selected + 1)
                    .min(self.faction_actions().len().saturating_sub(1));
            }
            UiAction::FocusNext if matches!(self.screen, Screen::Factions | Screen::Campaign) => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }
            UiAction::FocusPrevious
                if matches!(self.screen, Screen::Factions | Screen::Campaign) =>
            {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Relationships => {
                self.relationship_selected = (self.relationship_selected + 1)
                    .min(self.relationship_options().len().saturating_sub(1));
                self.scroll.story = 0;
                self.creation_message = None;
            }
            UiAction::FocusNext if self.screen == Screen::Relationships => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }
            UiAction::FocusPrevious if self.screen == Screen::Relationships => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Map => self.move_world_route(1),
            UiAction::MoveUp if self.screen == Screen::School => {
                self.school_selected = self.school_selected.saturating_sub(1);
            }
            UiAction::MoveUp if self.screen == Screen::Resources => {
                self.resource_selected = self.resource_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::Resources => {
                self.resource_selected =
                    (self.resource_selected + 1).min(self.resources_here().len().saturating_sub(1));
            }
            UiAction::MoveUp if self.screen == Screen::Puzzles => {
                self.puzzle_action_selected = self.puzzle_action_selected.saturating_sub(1);
                self.creation_message = None;
            }
            UiAction::MoveDown if self.screen == Screen::Puzzles => {
                self.puzzle_action_selected = (self.puzzle_action_selected + 1)
                    .min(self.puzzle_actions().len().saturating_sub(1));
                self.creation_message = None;
            }
            UiAction::MoveLeft if self.screen == Screen::Puzzles => self.move_puzzle(-1),
            UiAction::MoveRight if self.screen == Screen::Puzzles => self.move_puzzle(1),
            UiAction::MoveUp if self.screen == Screen::Exams => {
                self.exam_action_selected = self.exam_action_selected.saturating_sub(1);
                self.creation_message = None;
            }
            UiAction::MoveDown if self.screen == Screen::Exams => {
                self.exam_action_selected = (self.exam_action_selected + 1)
                    .min(self.exam_actions().len().saturating_sub(1));
                self.creation_message = None;
            }
            UiAction::MoveLeft if self.screen == Screen::Exams => self.move_exam(-1),
            UiAction::MoveRight if self.screen == Screen::Exams => self.move_exam(1),
            UiAction::FocusNext if self.screen == Screen::Exams => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }
            UiAction::FocusPrevious if self.screen == Screen::Exams => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::FocusNext if self.screen == Screen::Puzzles => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }
            UiAction::FocusPrevious if self.screen == Screen::Puzzles => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::RemoveSelection if self.screen == Screen::Puzzles => {
                self.puzzle_draft.pop();
                self.puzzle_action_selected = 0;
                self.creation_message = None;
            }
            UiAction::MoveUp
                if self.screen == Screen::Wait && self.wait_custom_minutes.is_none() =>
            {
                self.wait_selected = self.wait_selected.saturating_sub(1);
            }
            UiAction::MoveDown
                if self.screen == Screen::Wait && self.wait_custom_minutes.is_none() =>
            {
                self.wait_selected = (self.wait_selected + 1).min(WAIT_DURATIONS.len() - 1);
            }
            UiAction::MoveDown if self.screen == Screen::School => {
                self.school_selected = self
                    .school_selected
                    .saturating_add(1)
                    .min(self.engine.class_schedule().count().saturating_sub(1));
            }
            UiAction::MoveUp if self.screen == Screen::RecipeChoices => {
                self.recipe_choice_selected = self.recipe_choice_selected.saturating_sub(1);
            }
            UiAction::MoveLeft if self.screen == Screen::Ciphers => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::MoveRight if self.screen == Screen::Ciphers => {
                self.scroll.story = self.scroll.story.saturating_add(1);
            }
            UiAction::MoveUp if self.screen == Screen::Ciphers => {
                self.cipher_selected = self.cipher_selected.saturating_sub(1);
                self.scroll.story = 0;
                self.creation_message = None;
            }
            UiAction::MoveDown if self.screen == Screen::Ciphers => {
                self.cipher_selected =
                    (self.cipher_selected + 1).min(self.cipher_options().len().saturating_sub(1));
                self.scroll.story = 0;
                self.creation_message = None;
            }
            UiAction::MoveUp if self.screen == Screen::MetamorphMagic => {
                self.metamorph_selected = self.metamorph_selected.saturating_sub(1);
            }
            UiAction::MoveUp if self.screen == Screen::ConditionAppearance => {
                self.appearance_editor.selected = self.appearance_editor.selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::ConditionAppearance => {
                self.appearance_editor.selected = (self.appearance_editor.selected + 1)
                    .min(self.engine.appearance_conditions().len().saturating_sub(1));
            }
            UiAction::MoveDown if self.screen == Screen::MetamorphMagic => {
                self.metamorph_selected = (self.metamorph_selected + 1).min(2);
            }
            UiAction::MoveDown if self.screen == Screen::RecipeChoices => {
                self.recipe_choice_selected = self
                    .recipe_choice_selected
                    .saturating_add(1)
                    .min(self.deferred_choices().len().saturating_sub(1));
            }

            UiAction::MoveUp if self.screen == Screen::WorldConditions => {
                self.world_condition_selected = self.world_condition_selected.saturating_sub(1);
            }
            UiAction::MoveDown if self.screen == Screen::WorldConditions => {
                self.world_condition_selected =
                    self.world_condition_selected.saturating_add(1).min(
                        self.world_action_removable_conditions()
                            .len()
                            .saturating_sub(1),
                    );
            }

            UiAction::MoveLeft | UiAction::MoveRight if self.screen == Screen::Journal => {
                let tabs = self.available_journal_tabs();
                let current = tabs
                    .iter()
                    .position(|tab| *tab == self.journal_tab)
                    .unwrap_or(0);
                let step = if action == UiAction::MoveRight {
                    1
                } else {
                    tabs.len() - 1
                };
                self.journal_tab = tabs[(current + step) % tabs.len()];
                self.scroll.story = 0;
            }
            UiAction::MoveUp if matches!(self.screen, Screen::Journal | Screen::Planner) => {
                self.scroll.story = self.scroll.story.saturating_sub(1);
            }
            UiAction::MoveDown if matches!(self.screen, Screen::Journal | Screen::Planner) => {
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
                    self.engine
                        .dispatch_interactive(GameCommand::SelectPreviousChoice {
                            choice_count: self.combat_action_choice_count(),
                        });
                } else {
                    self.engine
                        .dispatch_interactive(GameCommand::SelectPreviousChoice {
                            choice_count: self.visible_choice_count(),
                        });
                }
            }
            UiAction::MoveDown if self.focus == Focus::Actions && self.screen == Screen::Story => {
                if self.engine.state().combat.is_some() {
                    self.engine
                        .dispatch_interactive(GameCommand::SelectNextChoice {
                            choice_count: self.combat_action_choice_count(),
                        });
                } else {
                    self.engine
                        .dispatch_interactive(GameCommand::SelectNextChoice {
                            choice_count: self.visible_choice_count(),
                        });
                }
            }

            UiAction::UseForesight(index) if self.screen == Screen::Exams => {
                self.confirm_exam_action(Some(usize::from(index)));
            }
            UiAction::UseForesight(index) if self.screen == Screen::Investigations => {
                self.confirm_investigation(Some(usize::from(index)));
            }
            UiAction::UseForesight(index) if self.screen == Screen::Ciphers => {
                self.decipher_cipher_with_foresight(usize::from(index));
            }
            UiAction::UseForesight(index) if self.screen == Screen::Crafting => {
                self.confirm_crafting_recipe_with_foresight(Some(usize::from(index)));
            }
            UiAction::UseForesight(index)
                if self.screen == Screen::Spellbook && self.spellbook_cast_pending =>
            {
                self.confirm_spellbook_cast_with_foresight(Some(usize::from(index)));
            }
            UiAction::UseForesight(index)
                if self.screen == Screen::Story && self.focus == Focus::Actions =>
            {
                self.confirm_story_choice_with_foresight(Some(usize::from(index)), false);
            }
            UiAction::UseOpponentForesight(index)
                if self.screen == Screen::Story && self.focus == Focus::Actions =>
            {
                self.confirm_story_choice_with_foresight(Some(usize::from(index)), true);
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
            UiAction::Confirm if self.screen == Screen::RecipeChoices => {
                self.confirm_deferred_recipe();
            }
            UiAction::Confirm if self.screen == Screen::Ciphers => {
                self.confirm_cipher();
            }
            UiAction::Confirm if self.screen == Screen::MetamorphMagic => {
                self.confirm_metamorph_magic();
            }
            UiAction::Confirm if self.screen == Screen::ConditionAppearance => {
                if self.appearance_editor.editing {
                    self.save_condition_appearance();
                } else {
                    self.edit_condition_appearance();
                }
            }
            UiAction::Confirm if self.screen == Screen::WorldConditions => {
                self.dismiss_selected_world_condition();
            }
            UiAction::Confirm if self.screen == Screen::School => {
                if let Some(session) = self.selected_class_id() {
                    self.dispatch_class_command(QuestSchoolCommand::AttendClass { session }, true);
                }
            }
            UiAction::Confirm if self.screen == Screen::Puzzles => self.confirm_puzzle_action(),
            UiAction::Confirm if self.screen == Screen::Relationships => {
                self.confirm_relationship_action();
            }
            UiAction::Confirm if self.screen == Screen::Factions => self.confirm_faction_action(),
            UiAction::Confirm if self.screen == Screen::Regions => self.confirm_regional_action(),
            UiAction::Confirm if self.screen == Screen::CompanionPlanner => {
                self.confirm_companion_world();
            }
            UiAction::Confirm if self.screen == Screen::Companions => {
                self.confirm_companion_action();
            }
            UiAction::Confirm if self.screen == Screen::Campaign => self.confirm_campaign_action(),
            UiAction::Confirm if self.screen == Screen::Investigations => {
                self.confirm_investigation(None);
            }
            UiAction::Confirm if self.screen == Screen::Exams => self.confirm_exam_action(None),
            UiAction::Confirm if self.screen == Screen::Wait => self.confirm_wait(),
            UiAction::Confirm if self.screen == Screen::Resources => {
                self.gather_selected_resource();
            }
            UiAction::ExcuseClass if self.screen == Screen::School => {
                if let Some(session) = self.selected_class_id() {
                    self.dispatch_class_command(QuestSchoolCommand::ExcuseClass { session }, false);
                }
            }
            UiAction::ContextAction if self.screen == Screen::School => {
                if let Some(session) = self.selected_class_id() {
                    self.dispatch_class_command(QuestSchoolCommand::SkipClass { session }, false);
                }
            }
            UiAction::ContextAction if self.screen == Screen::Shop => self.preview_shop_opening(),
            UiAction::ContextAction
                if self.screen == Screen::Map
                    && self.travel_pace_rules().is_some()
                    && self
                        .engine
                        .state()
                        .world
                        .as_ref()
                        .is_some_and(|world| world.journey.is_none()) =>
            {
                self.travel_pace = self.travel_pace.next();
            }
            UiAction::ContextAction if self.screen == Screen::Crafting => {
                self.crafting_deconstruction = !self.crafting_deconstruction;
                self.crafting_selected = 0;
                self.creation_message = None;
            }
            UiAction::ContextAction if self.screen == Screen::Inventory => {
                self.unattune_inventory_selection();
            }
            UiAction::EquipOffhandWeapon if self.screen == Screen::Inventory => {
                self.equip_inventory_offhand();
            }
            UiAction::IdentifyMagicItem if self.screen == Screen::Inventory => {
                self.stage_magic_item_identification();
            }
            UiAction::ContextAction if self.screen == Screen::Story => {
                self.open_world_conditions();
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
            UiAction::Wait
            | UiAction::OpenSchool
            | UiAction::OpenPlanner
            | UiAction::OpenResources
            | UiAction::OpenPuzzles
            | UiAction::OpenExams
            | UiAction::OpenCohorts
            | UiAction::OpenRelationships
            | UiAction::OpenFactions
            | UiAction::OpenRegions
            | UiAction::OpenCompanions
            | UiAction::OpenCompanionPlanner
            | UiAction::OpenCampaign
            | UiAction::OpenInvestigations
            | UiAction::ExcuseClass
            | UiAction::OpenCrafting
            | UiAction::OpenMetamorphMagic
            | UiAction::OpenConditionAppearance
            | UiAction::OpenCiphers
            | UiAction::OpenDeferredRecipes
            | UiAction::Confirm
            | UiAction::OpenInventory
            | UiAction::IdentifyMagicItem
            | UiAction::OpenShop
            | UiAction::OpenSpellbook
            | UiAction::CastSpell
            | UiAction::CastRitual
            | UiAction::FlexibleCasting
            | UiAction::OpenMetamagicSelection
            | UiAction::CycleFierceSpellIncrease
            | UiAction::CycleAreaCenter
            | UiAction::CycleConditionCurePrevious
            | UiAction::CycleConditionCureNext
            | UiAction::OpenLevelUp
            | UiAction::CycleSelectionMode
            | UiAction::RemoveSelection
            | UiAction::ContextAction
            | UiAction::EquipOffhandWeapon
            | UiAction::UseForesight(_)
            | UiAction::UseOpponentForesight(_)
            | UiAction::None => {}
        }
    }
}
