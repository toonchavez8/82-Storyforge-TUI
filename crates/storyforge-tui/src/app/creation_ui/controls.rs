//! Manage creation selection and ability generation controls.

use super::super::{
    AbilityGenerationMethod, AbilityScores, App, CreationCommand, CreationStepKind,
};

impl App {
    /// Moves a creation-list cursor while keeping it within its current data set.
    pub(in crate::app) fn move_creation_selection(&mut self, direction: isize) {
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
    pub(in crate::app) fn creation_action_count(&self) -> usize {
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
    pub(in crate::app) fn choose_ability_method(&mut self, method: AbilityGenerationMethod) {
        if self.dispatch_creation(CreationCommand::ChooseAbilityMethod { method })
            && method == AbilityGenerationMethod::DigitalRoll
        {
            self.dispatch_creation(CreationCommand::RollAbilityScores);
            self.ability_pool_selected = 0;
        }
        self.creation_selected = 0;
    }

    /// Applies the controls for the ability-score stage.
    pub(in crate::app) fn confirm_ability_scores(&mut self) {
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
}
