//! Open character, journal, and world panels.

use super::{App, Focus, Screen, ShopMode, UiAction};

impl App {
    #[expect(
        clippy::too_many_lines,
        reason = "ordered action guards keep this screen group's navigation together"
    )]
    pub(in crate::app) fn route_panels(&mut self, action: UiAction) -> bool {
        match action {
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
            _ => return false,
        }
        true
    }
}
