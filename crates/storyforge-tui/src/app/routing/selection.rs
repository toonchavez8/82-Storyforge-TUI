//! Navigate inventory, spellbook, and level-up selections.

use super::{App, CreationStepKind, Focus, GameCommand, LevelUpMode, Screen, UiAction};

impl App {
    #[expect(
        clippy::too_many_lines,
        reason = "ordered action guards keep this screen group's navigation together"
    )]
    pub(in crate::app) fn route_selection(&mut self, action: UiAction) -> bool {
        match action {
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
            _ => return false,
        }
        true
    }
}
