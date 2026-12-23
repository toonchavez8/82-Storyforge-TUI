//! Navigate world, school, and companion screens.

use super::{App, Screen, UiAction, WAIT_DURATIONS};

impl App {
    #[expect(
        clippy::too_many_lines,
        reason = "ordered action guards keep this screen group's navigation together"
    )]
    pub(in crate::app) fn route_world_navigation(&mut self, action: UiAction) -> bool {
        match action {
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
            _ => return false,
        }
        true
    }
}
