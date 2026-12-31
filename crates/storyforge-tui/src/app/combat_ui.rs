//! Combat actions and pending reaction prompts.

use super::{
    App, CombatAction, CombatTarget, GameCommand, GameEvent, HostileSpellInterruptionOptions,
    SpellDeflectionOptions, TargetedSpellReactionOptions, hostile_spell_interruption_options,
    spell_deflection_options, targeted_spell_reaction_options,
};

impl App {
    /// Applies the player's pre-roll choice for an added opponent's attack.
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

    /// Lists stable-ID targets for the selected combat action, in authored order.
    pub(crate) fn selected_combat_action_targets(&self) -> Vec<CombatTarget> {
        let actions = self.combat_actions();
        match actions.get(self.engine.state().selected_choice % actions.len().max(1)) {
            Some(CombatAction::UnarmedStrike) => self.engine.duel_unarmed_strike_targets(),
            Some(
                CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded,
            ) => self.engine.duel_weapon_strike_targets(),
            Some(CombatAction::CleaveExtraAttack) => self.engine.duel_cleave_attack_targets(),
            Some(CombatAction::CalmBeast) => self.engine.duel_calm_beast_targets(),
            _ => Vec::new(),
        }
    }

    /// Returns the selected action target, falling back to the first legal target.
    pub(crate) fn selected_combat_action_target(&self) -> Option<CombatTarget> {
        let targets = self.selected_combat_action_targets();
        if targets.contains(&self.combat_action_target) {
            Some(self.combat_action_target)
        } else {
            targets.first().copied()
        }
    }

    /// Cycles the selected combat action through its legal stable-ID targets.
    pub(in crate::app) fn cycle_combat_action_target(&mut self) {
        let targets = self.selected_combat_action_targets();
        if targets.len() < 2 {
            return;
        }
        let current = targets
            .iter()
            .position(|target| *target == self.combat_action_target)
            .unwrap_or_default();
        self.combat_action_target = targets[(current + 1) % targets.len()];
        self.pending_combat_action = None;
        self.pending_combat_foresight = None;
        let name = self.combat_action_target_name(self.combat_action_target);
        self.creation_message = Some(format!(
            "Action target: {name}. Press Tab to cycle, then Enter to confirm."
        ));
    }

    fn combat_action_target_name(&self, target: CombatTarget) -> String {
        let Some(combat) = self.engine.state().combat.as_ref() else {
            return "opponent".to_owned();
        };
        match target {
            CombatTarget::Player => "you".to_owned(),
            CombatTarget::Enemy => "opponent".to_owned(),
            CombatTarget::AdditionalOpponent(id) => combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
                .map_or_else(|| "opponent".to_owned(), |opponent| opponent.name.clone()),
            CombatTarget::Ally(id) => combat
                .setup
                .battlefield
                .as_ref()
                .and_then(|field| field.allies.iter().find(|ally| ally.id == id))
                .map_or_else(|| format!("ally {}", id.0), |ally| ally.name.clone()),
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

    pub(in crate::app) fn surrender_actions(&self) -> Option<Vec<CombatAction>> {
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(storyforge_core::CombatState::surrender_demand_status)
            == Some(storyforge_core::SurrenderDemandStatus::Pending)
        {
            return Some(vec![
                CombatAction::RespondToSurrenderDemand { accept: true },
                CombatAction::RespondToSurrenderDemand { accept: false },
            ]);
        }
        if let Some(
            status @ (storyforge_core::SurrenderStatus::Pending
            | storyforge_core::SurrenderStatus::TermsRequested),
        ) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(storyforge_core::CombatState::surrender_status)
        {
            let mut responses = vec![
                CombatAction::RespondToSurrender {
                    response: storyforge_core::SurrenderResponse::Accept,
                },
                CombatAction::RespondToSurrender {
                    response: storyforge_core::SurrenderResponse::Refuse,
                },
            ];
            if status == storyforge_core::SurrenderStatus::Pending {
                responses.push(CombatAction::RespondToSurrender {
                    response: storyforge_core::SurrenderResponse::DemandTerms,
                });
            }
            return Some(responses);
        }
        None
    }

    /// Actions shown by the duel and accepted by the selection cursor.
    pub(crate) fn combat_actions(&self) -> Vec<CombatAction> {
        if let Some(actions) = self.pending_combat_choice_actions() {
            return actions;
        }
        if let Some(responses) = self.surrender_actions() {
            return responses;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.enemy_hp == 0)
            && self.engine.duel_stabilization_available()
        {
            return vec![CombatAction::AttemptStabilization];
        }
        let mut actions = Vec::new();
        if !self.engine.duel_opponent_has_full_cover()
            && !self.engine.duel_has_casting_restrictions()
        {
            actions.extend([CombatAction::CastCantrip, CombatAction::CastLeveledSpell]);
        }
        actions.extend([CombatAction::UseItem, CombatAction::AttemptEscape]);
        actions.extend(
            self.engine
                .duel_class_healing_options()
                .into_iter()
                .map(|(feature_index, _)| CombatAction::UseClassHealing { feature_index }),
        );
        if self.engine.duel_unarmed_strike_available() {
            actions.push(CombatAction::UnarmedStrike);
        }
        if self.engine.duel_charm_action_available() {
            actions.push(CombatAction::UseCharmAction);
        }
        if self.engine.duel_calm_beast_available() {
            actions.push(CombatAction::CalmBeast);
        }
        if self.engine.duel_grapple_available() {
            actions.push(CombatAction::Grapple);
        }
        if self.engine.duel_martial_pin_available() {
            actions.push(CombatAction::MartialPin);
        }
        if self.engine.duel_martial_takedown_available() {
            actions.push(CombatAction::MartialTakedown);
        }
        if self.engine.duel_release_grapple_available() {
            actions.push(CombatAction::ReleaseGrapple);
        }
        self.add_combat_scene_actions(&mut actions);
        self.add_weapon_strike_actions(&mut actions);
        if self.engine.sustained_spell_action_title().is_some() {
            actions.push(CombatAction::UseSustainedSpell);
        }
        if self.engine.dedication_upkeep_title().is_some() {
            actions.push(CombatAction::MaintainDedication);
        }
        if self.engine.can_release_concentration() {
            actions.push(CombatAction::ReleaseConcentration);
        }
        for action in [
            CombatAction::MoveCloser,
            CombatAction::MoveAway,
            CombatAction::MoveThroughOpponent,
        ] {
            if self.engine.duel_movement_destination(action).is_some() {
                actions.push(action);
            }
        }
        if self.engine.duel_stand_cost().is_some() {
            actions.push(CombatAction::StandUp);
        }
        self.add_condition_combat_actions(&mut actions);
        if self.engine.duel_bonus_action_excludes_action() {
            actions.retain(|action| {
                matches!(
                    action,
                    CombatAction::ReleaseConcentration
                        | CombatAction::ReleaseGrapple
                        | CombatAction::DismissSummon { .. }
                        | CombatAction::MoveCloser
                        | CombatAction::MoveAway
                        | CombatAction::MoveThroughOpponent
                        | CombatAction::StandUp
                )
            });
            actions.insert(0, CombatAction::EndTurn);
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.action_surge_phase.is_some())
            && !actions.contains(&CombatAction::EndTurn)
        {
            actions.push(CombatAction::EndTurn);
        }
        actions
    }

    /// Keeps pending combat choices limited to their authored response options.
    fn pending_combat_choice_actions(&self) -> Option<Vec<CombatAction>> {
        let combat = self.engine.state().combat.as_ref()?;
        if combat.pending_cleave_attack.is_some() {
            Some(vec![CombatAction::CleaveExtraAttack, CombatAction::EndTurn])
        } else if combat.pending_offhand_attack {
            Some(vec![
                CombatAction::WeaponStrikeWithOffhand,
                CombatAction::EndTurn,
            ])
        } else if combat.pending_martial_grapple {
            Some(vec![CombatAction::MartialGrapple, CombatAction::EndTurn])
        } else {
            None
        }
    }

    pub(in crate::app) fn add_weapon_strike_actions(&self, actions: &mut Vec<CombatAction>) {
        if self.engine.duel_weapon_strike_available() {
            actions.push(CombatAction::WeaponStrike);
        }
        if self.engine.duel_weapon_strike_reroll_available() {
            actions.push(CombatAction::WeaponStrikeRerollLowDamage);
        }
        if self.engine.duel_versatile_weapon_strike_available() {
            actions.push(CombatAction::WeaponStrikeVersatileTwoHanded);
        }
        if self.engine.duel_nick_offhand_attack_available() {
            actions.push(CombatAction::WeaponStrikeWithOffhand);
        }
        if self.engine.duel_weapon_throw_available() {
            actions.push(CombatAction::WeaponThrow);
        }
        if let Some(combat) = self.engine.state().combat.as_ref() {
            for (index, _) in combat.dropped_objects.iter().enumerate() {
                if let Ok(object_index) = u16::try_from(index)
                    && self
                        .engine
                        .duel_thrown_weapon_recovery_available(object_index)
                {
                    actions.push(CombatAction::RecoverThrownWeapon { object_index });
                }
            }
        }
    }

    pub(in crate::app) fn add_combat_scene_actions(&self, actions: &mut Vec<CombatAction>) {
        if let Some(combat) = self.engine.state().combat.as_ref() {
            if self.engine.duel_hit_point_sensing_available() {
                actions.push(CombatAction::SenseHitPoints);
            }
            if combat
                .pending_delayed_spell
                .as_ref()
                .is_some_and(|pending| pending.ready_on_round == combat.round)
            {
                actions.push(CombatAction::CompleteDelayedSpell);
            }
            for (index, counter) in combat.counters().iter().enumerate() {
                if let Ok(index) = u16::try_from(index)
                    && self.engine.state().character.is_some()
                    && counter.known_by(self.engine.state().character.as_ref())
                {
                    actions.push(CombatAction::PrepareCounter { index });
                }
            }
            for (index, _) in combat.available_interactables() {
                actions.push(CombatAction::UseInteractable { index });
            }
            for (index, _) in combat.available_summon_calls() {
                actions.push(CombatAction::CallSummon { index });
            }
            for (summon_index, interaction_index, _) in combat.available_summon_interactions() {
                actions.push(CombatAction::UseSummon {
                    summon_index,
                    interaction_index,
                });
            }
            for (index, _) in combat.available_summon_dismissals() {
                actions.push(CombatAction::DismissSummon { index });
            }
            if combat.can_intimidate() {
                actions.push(CombatAction::Intimidate);
            }
            for object_index in 0..combat.enemy_held_objects.len() {
                let Ok(object_index) = u16::try_from(object_index) else {
                    continue;
                };
                if self.engine.duel_disarm_available(object_index) {
                    actions.push(CombatAction::Disarm { object_index });
                }
                for take in [false, true] {
                    if self
                        .engine
                        .duel_martial_disarm_available(object_index, take)
                    {
                        actions.push(CombatAction::MartialDisarm { object_index, take });
                    }
                }
            }
        }
    }

    pub(in crate::app) fn add_condition_combat_actions(&self, actions: &mut Vec<CombatAction>) {
        for index in 0..self.engine.player_action_removable_conditions().len() {
            if let Ok(condition_index) = u16::try_from(index) {
                actions.push(CombatAction::RemoveActionRemovableCondition { condition_index });
            }
        }
        for index in 0..self.engine.player_bonus_removable_conditions().len() {
            if let Ok(condition_index) = u16::try_from(index) {
                actions.push(CombatAction::DismissBonusCondition { condition_index });
            }
        }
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

    pub(crate) fn combat_action_choice_count(&self) -> usize {
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_additional_opponent_foresight.is_some())
        {
            return 1;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_protection_attack.is_some())
        {
            return 2;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| !combat.pending_hazard_resistances.is_empty())
        {
            return 2;
        }
        if let Some(pending) = self
            .engine
            .state()
            .combat
            .as_ref()
            .and_then(|combat| combat.pending_condition_resistance.as_ref())
        {
            return pending.conditions.len().saturating_add(1);
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some())
        {
            return self
                .pending_hostile_spell_options()
                .as_ref()
                .map_or(0, |options| {
                    options.redirect_targets.len().saturating_add(1)
                })
                + self
                    .pending_hostile_spell_interruption_options()
                    .as_ref()
                    .map_or(0, |options| options.slot_levels.len())
                + self
                    .pending_targeted_spell_reaction_options()
                    .as_ref()
                    .map_or(0, |options| options.slot_levels.len())
                + usize::from(self.pending_prepared_counter().is_some())
                + 1;
        }
        self.combat_actions().len()
    }
}
