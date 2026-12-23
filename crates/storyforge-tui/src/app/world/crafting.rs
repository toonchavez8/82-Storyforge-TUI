//! Crafting, deconstruction, and deferred recipe choices.

use super::super::{
    App, ContentId, Focus, GameCommand, GameEvent, IngredientQuality, InspirationAction,
    PendingInspiration, Screen,
};

impl App {
    /// Moves the recipe cursor within the current learned recipe list.
    pub(in crate::app) fn move_crafting_selection(&mut self, direction: isize) {
        let count = if self.crafting_deconstruction {
            self.engine.potion_deconstruction_items().len()
        } else {
            self.known_crafting_recipes().len()
        };
        if count == 0 {
            self.crafting_selected = 0;
            return;
        }
        self.crafting_selected = self
            .crafting_selected
            .saturating_add_signed(direction)
            .min(count - 1);
    }

    /// Cycles the transient assessed grade for a matrix-based crafting preview.
    pub(in crate::app) fn cycle_crafting_ingredient_quality(&mut self, direction: isize) {
        let grades = [
            IngredientQuality::Poor,
            IngredientQuality::Normal,
            IngredientQuality::Superior,
        ];
        let current = grades
            .iter()
            .position(|grade| *grade == self.crafting_ingredient_quality)
            .unwrap_or(1);
        let next = match direction.cmp(&0) {
            std::cmp::Ordering::Less if current == 0 => grades.len() - 1,
            std::cmp::Ordering::Less => current - 1,
            std::cmp::Ordering::Greater => (current + 1) % grades.len(),
            std::cmp::Ordering::Equal => current,
        };
        self.crafting_ingredient_quality = grades[next];
    }

    /// Confirms the selected recipe after its live preview has been shown.
    pub(in crate::app) fn confirm_crafting_recipe(&mut self) {
        self.confirm_crafting_recipe_with_foresight(None);
    }

    pub(in crate::app) fn confirm_crafting_recipe_with_foresight(
        &mut self,
        foresight: Option<usize>,
    ) {
        if self.crafting_deconstruction {
            self.confirm_potion_deconstruction(foresight);
            return;
        }
        let Some(recipe) = self
            .known_crafting_recipes()
            .get(self.crafting_selected)
            .map(|recipe| recipe.id.clone())
        else {
            return;
        };
        if foresight.is_some() && !self.engine.can_use_crafting_foresight(&recipe) {
            return;
        }
        let selected = self
            .known_crafting_recipes()
            .get(self.crafting_selected)
            .is_some_and(|definition| definition.ingredient_quality.is_some());
        let grade = selected.then_some(self.crafting_ingredient_quality);
        if self
            .engine
            .crafting_preview_for_ingredient_quality(&recipe, grade)
            .is_none_or(|preview| preview.blocked_reason.is_some())
        {
            return;
        }
        if foresight.is_none()
            && grade.is_none()
            && let Some((roll, dc)) = self.engine.crafting_inspiration_preview(&recipe)
        {
            self.pending_inspiration = Some(PendingInspiration {
                action: InspirationAction::Craft(recipe),
                roll,
                dc: i16::from(dc),
            });
            return;
        }

        let command = if let Some(roll_index) = foresight {
            GameCommand::CraftRecipeWithForesight { recipe, roll_index }
        } else if let Some(grade) = grade {
            GameCommand::CraftRecipeWithIngredientQuality {
                recipe,
                ingredient_quality: grade,
            }
        } else {
            GameCommand::CraftRecipe { recipe }
        };
        self.finish_crafting_command(command);
    }

    pub(in crate::app) fn finish_crafting_command(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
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

    pub(in crate::app) fn confirm_potion_deconstruction(&mut self, foresight: Option<usize>) {
        let Some(item) = self
            .engine
            .potion_deconstruction_items()
            .get(self.crafting_selected)
            .cloned()
        else {
            return;
        };
        if let Err(reason) = self
            .engine
            .potion_deconstruction_preview(item.instance_id, self.deconstruction_slot)
        {
            self.creation_message = Some(reason);
            return;
        }
        if foresight.is_some()
            && !self
                .engine
                .can_use_potion_deconstruction_foresight(item.instance_id, self.deconstruction_slot)
        {
            return;
        }
        if foresight.is_none()
            && let Some((roll, dc)) = self.engine.potion_deconstruction_inspiration_preview(
                item.instance_id,
                self.deconstruction_slot,
            )
        {
            self.pending_inspiration = Some(PendingInspiration {
                action: InspirationAction::Potion(item.instance_id, self.deconstruction_slot),
                roll,
                dc: i16::from(dc),
            });
            return;
        }
        let command = if let Some(roll_index) = foresight {
            GameCommand::DeconstructPotionWithForesight {
                item: item.instance_id,
                slot_level: self.deconstruction_slot,
                roll_index,
            }
        } else {
            GameCommand::DeconstructPotion {
                item: item.instance_id,
                slot_level: self.deconstruction_slot,
            }
        };
        self.finish_potion_deconstruction(command);
    }

    pub(in crate::app) fn finish_potion_deconstruction(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if let Some(result) = events.iter().find_map(|event| match event {
            GameEvent::PotionDeconstructed(result) => Some(result),
            _ => None,
        }) {
            self.creation_message = Some(if let Some(recipe) = &result.learned_recipe {
                format!(
                    "Analysis succeeded ({}). Learned {recipe}.",
                    result.check.total
                )
            } else {
                format!(
                    "Analysis failed ({}). The potion was destroyed.",
                    result.check.total
                )
            });
            self.crafting_selected = 0;
            if let Err(error) = self.persist_save() {
                self.creation_message =
                    Some(format!("Analysis resolved, but saving failed: {error}"));
            }
        }
    }

    /// Lists recipe options that a completed character still needs to select.
    pub(crate) fn deferred_recipe_choices(&self) -> Vec<(ContentId, ContentId)> {
        let Some(campaign) = self.campaign.as_ref() else {
            return Vec::new();
        };
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        storyforge_core::available_deferred_recipe_choices(character, &campaign.ruleset.catalog)
    }

    pub(in crate::app) fn deferred_feature_choices(&self) -> Vec<(ContentId, ContentId)> {
        let Some(campaign) = self.campaign.as_ref() else {
            return Vec::new();
        };
        let Some(character) = self.engine.state().character.as_ref() else {
            return Vec::new();
        };
        storyforge_core::available_deferred_feature_choices(character, &campaign.ruleset.catalog)
    }

    /// Lists choices that the ruleset grants during play.
    pub(crate) fn deferred_choices(&self) -> Vec<(ContentId, ContentId)> {
        let mut choices = self.deferred_recipe_choices();
        choices.extend(self.deferred_feature_choices());
        choices
    }

    pub(in crate::app) fn open_deferred_recipes(&mut self) {
        if self.deferred_choices().is_empty() {
            return;
        }
        self.screen = Screen::RecipeChoices;
        self.recipe_choice_selected = 0;
        self.creation_message = None;
        self.select_focus(Focus::Actions);
    }

    pub(in crate::app) fn confirm_deferred_recipe(&mut self) {
        let Some((category, option)) = self
            .deferred_choices()
            .get(self.recipe_choice_selected)
            .cloned()
        else {
            return;
        };
        let command = if self
            .deferred_feature_choices()
            .contains(&(category.clone(), option.clone()))
        {
            GameCommand::ChooseDeferredFeature { category, option }
        } else {
            GameCommand::ChooseDeferredRecipe { category, option }
        };
        let events = self.engine.dispatch_interactive(command);
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.recipe_choice_selected = 0;
        if self.deferred_choices().is_empty() {
            self.screen = Screen::Story;
        }
        self.creation_message = Some("Choice recorded.".to_owned());
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Choice recorded, but the save failed: {error}"));
        }
    }
}
