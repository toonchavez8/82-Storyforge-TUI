//! Player choices and command dispatch for pending combat reactions.

use super::super::{
    App, CombatTarget, GameCommand, GameEvent, HostileSpellInterruptionOptions,
    SpellDeflectionOptions, TargetedSpellReactionOptions, hostile_spell_interruption_options,
    spell_deflection_options, targeted_spell_reaction_options,
};

impl App {
    pub(in crate::app) fn confirm_additional_opponent_foresight(
        &mut self,
        roll_index: Option<usize>,
    ) {
        let command = roll_index.map_or(GameCommand::DeclineCombatReaction, |roll_index| {
            GameCommand::UseAdditionalOpponentAttackForesight { roll_index }
        });
        let events = self.dispatch_combat_reaction(command);
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = Some(if roll_index.is_some() {
            "Foresight replaced the added opponent's attack roll.".to_owned()
        } else {
            "The added opponent rolls its attack normally.".to_owned()
        });
        if let Err(error) = self.persist_save() {
            self.creation_message =
                Some(format!("The attack resolved, but the save failed: {error}"));
        }
    }

    /// Applies the player's pre-roll choice for an added opponent's condition save.
    pub(in crate::app) fn confirm_additional_opponent_condition_foresight(
        &mut self,
        roll_index: Option<usize>,
    ) {
        let command = roll_index.map_or(GameCommand::DeclineCombatReaction, |roll_index| {
            GameCommand::UseAdditionalOpponentConditionSaveForesight { roll_index }
        });
        let events = self.dispatch_combat_reaction(command);
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = Some(if roll_index.is_some() {
            "Foresight replaced the added opponent's condition save.".to_owned()
        } else {
            "The added opponent rolls its condition save normally.".to_owned()
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "The response resolved, but the save failed: {error}"
            ));
        }
    }

    pub(in crate::app) fn confirm_hostile_spell_reaction(&mut self) {
        let options = self.pending_hostile_spell_options();
        let interruption = self.pending_hostile_spell_interruption_options();
        let targeted_reaction = self.pending_targeted_spell_reaction_options();
        let selected = self.engine.state().selected_choice;
        let deflection_choices = options.as_ref().map_or(0, |options| {
            options.redirect_targets.len().saturating_add(1)
        });
        let interruption_start = deflection_choices;
        let interruption_end = interruption_start
            + interruption
                .as_ref()
                .map_or(0, |options| options.slot_levels.len());
        let targeted_reaction_start = interruption_end;
        let targeted_reaction_end = targeted_reaction_start
            + targeted_reaction
                .as_ref()
                .map_or(0, |options| options.slot_levels.len());
        let has_counter = self.pending_prepared_counter().is_some();
        let choice_count = targeted_reaction_end + usize::from(has_counter) + 1;
        let choice = selected % choice_count;
        let command = if choice < deflection_choices {
            let redirect_target = choice
                .checked_sub(1)
                .and_then(|index| options.as_ref()?.redirect_targets.get(index).copied());
            GameCommand::DeflectHostileSpell { redirect_target }
        } else if choice < interruption_end {
            let options = interruption
                .as_ref()
                .expect("the choice index is within interruption options");
            GameCommand::CastSpellAtTarget {
                spell: options.spell.clone(),
                slot_level: Some(options.slot_levels[choice - interruption_start]),
                character_level: self.spellbook_character_level(),
                target: CombatTarget::Enemy,
            }
        } else if choice < targeted_reaction_end {
            let options = targeted_reaction
                .as_ref()
                .expect("the choice index is within targeted spell reaction options");
            GameCommand::CastSpellAtTarget {
                spell: options.spell.clone(),
                slot_level: Some(options.slot_levels[choice - targeted_reaction_start]),
                character_level: self.spellbook_character_level(),
                target: CombatTarget::Player,
            }
        } else if has_counter && choice == targeted_reaction_end {
            GameCommand::UsePreparedCounter
        } else {
            GameCommand::DeclineCombatReaction
        };
        let was_deflection = matches!(&command, GameCommand::DeflectHostileSpell { .. });
        let was_targeted_reaction = matches!(
            &command,
            GameCommand::CastSpellAtTarget {
                target: CombatTarget::Player,
                ..
            }
        );
        let was_interruption = matches!(
            &command,
            GameCommand::CastSpellAtTarget {
                target: CombatTarget::Enemy,
                ..
            }
        );
        let was_counter = matches!(&command, GameCommand::UsePreparedCounter);
        let events = self.dispatch_combat_reaction(command);
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = Some(if was_deflection {
            "Spell Deflection resolved.".to_owned()
        } else if was_targeted_reaction {
            "Shield reaction resolved.".to_owned()
        } else if was_interruption {
            "Langlock reaction resolved.".to_owned()
        } else if was_counter {
            "The prepared counter resolved.".to_owned()
        } else {
            "The opponent's spell resolves.".to_owned()
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "The spell reaction resolved, but the save failed: {error}"
            ));
        }
    }

    pub(in crate::app) fn confirm_condition_resistance(&mut self) {
        let selected = self.engine.state().selected_choice;
        if let Some(pending) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.pending_hazard_resistances.first())
        {
            let command = if selected.is_multiple_of(2) {
                GameCommand::ResistCombatCondition {
                    condition: pending.condition.clone(),
                }
            } else {
                GameCommand::DeclineCombatReaction
            };
            let resisted = matches!(command, GameCommand::ResistCombatCondition { .. });
            let events = self.dispatch_combat_reaction(command);
            if let Some(GameEvent::CommandRejected { reason }) = events.first() {
                self.creation_message = Some(reason.clone());
                return;
            }
            self.record_game_rolls(&events);
            self.sync_character_from_engine();
            self.creation_message = Some(if resisted {
                "Giant's Blood resisted the condition.".to_owned()
            } else {
                "You let the condition remain.".to_owned()
            });
            if let Err(error) = self.persist_save() {
                self.creation_message = Some(format!(
                    "The condition reaction resolved, but the save failed: {error}"
                ));
            }
            return;
        }
        let Some(pending) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.pending_condition_resistance.as_ref())
        else {
            return;
        };
        let condition = pending.conditions.get(selected).cloned();
        let resisted = condition.is_some();
        let events = self.dispatch_combat_reaction(
            condition.map_or(GameCommand::DeclineCombatReaction, |condition| {
                GameCommand::ResistCombatCondition { condition }
            }),
        );
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = Some(if resisted {
            "Giant's Blood resisted the condition.".to_owned()
        } else {
            "You let the spell's condition remain.".to_owned()
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "The condition reaction resolved, but the save failed: {error}"
            ));
        }
    }

    /// Resolves the pre-roll Protection prompt and persists the resumed attack.
    pub(in crate::app) fn confirm_protection_reaction(&mut self) {
        let Some(pending) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.pending_protection_attack.as_ref())
        else {
            return;
        };
        let target = pending.target;
        let use_protection = self.engine.state().selected_choice.is_multiple_of(2);
        let command = if use_protection {
            GameCommand::UseProtectionReaction
        } else {
            GameCommand::DeclineCombatReaction
        };
        let events = self.dispatch_combat_reaction(command);
        if let Some(GameEvent::CommandRejected { reason }) = events.first() {
            self.creation_message = Some(reason.clone());
            return;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        let ally_name = self.combat_action_target_name(target);
        self.creation_message = Some(if use_protection {
            format!("Protection imposed disadvantage on the attack against {ally_name}.")
        } else {
            format!("You let the attack against {ally_name} proceed.")
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!(
                "The Protection reaction resolved, but the save failed: {error}"
            ));
        }
    }

    pub(in crate::app) fn dispatch_combat_reaction(
        &mut self,
        command: GameCommand,
    ) -> Vec<GameEvent> {
        let Some(prompt) = self.engine.state().combat_reaction_prompt() else {
            return self.engine.dispatch_interactive(command);
        };
        self.engine
            .dispatch_interactive(GameCommand::ResolveCombatReaction {
                prompt: prompt.id,
                command: Box::new(command),
            })
    }

    pub(crate) fn pending_hostile_spell_options(&self) -> Option<SpellDeflectionOptions> {
        let campaign = self.campaign.as_ref()?;
        spell_deflection_options(self.engine.state(), &campaign.ruleset.catalog)
    }

    pub(crate) fn pending_prepared_counter(&self) -> Option<&storyforge_core::CounterDefinition> {
        self.engine
            .state()
            .combat
            .as_ref()?
            .pending_counter()
            .filter(|counter| counter.known_by(self.engine.state().character.as_ref()))
    }

    pub(crate) fn pending_hostile_spell_interruption_options(
        &self,
    ) -> Option<HostileSpellInterruptionOptions> {
        let campaign = self.campaign.as_ref()?;
        hostile_spell_interruption_options(self.engine.state(), &campaign.ruleset.catalog)
    }

    pub(crate) fn pending_targeted_spell_reaction_options(
        &self,
    ) -> Option<TargetedSpellReactionOptions> {
        let campaign = self.campaign.as_ref()?;
        targeted_spell_reaction_options(self.engine.state(), &campaign.ruleset.catalog)
    }
}
