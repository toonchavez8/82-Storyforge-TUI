//! Navigate creation, crafting, and selection workflows.

use super::{App, Focus, Screen, UiAction};

impl App {
    pub(in crate::app) fn route_creation_navigation(&mut self, action: UiAction) -> bool {
        match action {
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
            _ => return false,
        }
        true
    }
}
