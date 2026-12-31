//! Story choices and their command results.

use super::{
    App, CombatTarget, ContentPreference, GameCommand, InspirationAction, PendingInspiration,
    SceneChoiceSelection, scene_condition_matches_with_relationships,
};

impl App {
    /// Resolves the currently highlighted visible story choice through the core engine.
    pub(in crate::app) fn confirm_story_choice(&mut self) {
        self.confirm_story_choice_with_foresight(None, false);
    }

    pub(in crate::app) fn confirm_combat_action_with_foresight(
        &mut self,
        foresight: Option<usize>,
        opponent: bool,
    ) {
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_additional_opponent_foresight.is_some())
        {
            self.confirm_additional_opponent_foresight(foresight);
            return;
        }
        if self.engine.state().combat.as_ref().is_some_and(|combat| {
            combat
                .pending_additional_opponent_condition_foresight
                .is_some()
        }) {
            self.confirm_additional_opponent_condition_foresight(foresight);
            return;
        }
        if self.confirm_pending_combat_reaction() {
            return;
        }
        let actions = self.combat_actions();
        let action = actions[self.engine.state().selected_choice % actions.len()];
        let target = self
            .selected_combat_action_target()
            .unwrap_or(CombatTarget::Enemy);
        let foresight = foresight.map(|index| (index, opponent)).or_else(|| {
            self.pending_combat_foresight
                .filter(|(pending, _, _)| *pending == action)
                .map(|(_, index, opponent)| (index, opponent))
        });
        if let Some((index, opponent)) = foresight {
            let supported = if opponent {
                action.supports_opponent_foresight() && self.engine.can_use_spell_foresight()
            } else {
                action.supports_foresight_attack() || action.supports_foresight_check()
            };
            if !supported || self.engine.state().foresight_rolls.get(index).is_none() {
                return;
            }
            if self.settings.confirm_combat_actions
                && self.pending_combat_foresight != Some((action, index, opponent))
            {
                self.pending_combat_foresight = Some((action, index, opponent));
                self.creation_message =
                    Some("Press Enter to confirm Foresight, or Esc to cancel.".into());
                return;
            }
        } else if self.settings.confirm_combat_actions && self.pending_combat_action != Some(action)
        {
            self.pending_combat_action = Some(action);
            self.creation_message = Some("Press Enter again to confirm, or Esc to cancel.".into());
            return;
        }
        if action == storyforge_core::CombatAction::WeaponStrikeRerollLowDamage
            && !foresight.is_some_and(|(_, is_opponent)| is_opponent)
        {
            self.pending_combat_action = None;
            self.pending_combat_foresight = None;
            self.begin_weapon_damage_reroll_choice(foresight.map(|(index, _)| index));
            return;
        }
        self.pending_combat_action = None;
        self.pending_combat_foresight = None;
        self.creation_message = None;
        let command = if target == CombatTarget::Enemy {
            match foresight {
                Some((roll_index, true)) => {
                    GameCommand::CombatActionWithOpponentForesight { action, roll_index }
                }
                Some((roll_index, false)) => {
                    GameCommand::CombatActionWithForesight { action, roll_index }
                }
                None => GameCommand::CombatAction { action },
            }
        } else {
            match foresight {
                Some((roll_index, false)) => GameCommand::CombatActionAtTargetWithForesight {
                    action,
                    target,
                    roll_index,
                },
                Some((_, true)) => unreachable!("direct strikes do not use opponent Foresight"),
                None => GameCommand::CombatActionAtTarget { action, target },
            }
        };
        let events = self.engine.dispatch_interactive(command);
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        let _ = self.persist_save();
    }

    /// Resolves an existing reaction prompt before accepting another combat action.
    ///
    /// A pending prompt owns the next command slot, so normal combat actions must
    /// remain blocked until the player chooses or declines that reaction.
    fn confirm_pending_combat_reaction(&mut self) -> bool {
        if self.engine.state().combat.as_ref().is_some_and(|combat| {
            combat.pending_condition_resistance.is_some()
                || !combat.pending_hazard_resistances.is_empty()
        }) {
            self.confirm_condition_resistance();
            return true;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_protection_attack.is_some())
        {
            self.confirm_protection_reaction();
            return true;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some())
        {
            self.confirm_hostile_spell_reaction();
            return true;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_additional_opponent_foresight.is_some())
        {
            return true;
        }
        if self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_attack.is_some())
        {
            return true;
        }
        false
    }

    pub(in crate::app) fn confirm_story_choice_with_foresight(
        &mut self,
        foresight: Option<usize>,
        opponent: bool,
    ) {
        if self.engine.state().combat.is_some() {
            self.confirm_combat_action_with_foresight(foresight, opponent);
            return;
        }
        let selected = self.engine.state().selected_choice;
        let Some(choice) = self.visible_choices().get(selected).copied() else {
            return;
        };
        let choice = Box::new(SceneChoiceSelection {
            choice_id: choice.id.clone(),
            hidden: choice.hidden,
            disabled: choice.disabled,
            condition: choice.condition.clone(),
            target: choice.target.clone(),
            effects: choice.effects.clone(),
            check: choice.check.clone(),
            combat: choice.combat.clone(),
        });
        if opponent {
            return;
        }
        if foresight.is_none()
            && let Some(roll) = self.engine.heroic_inspiration_scene_preview(&choice)
        {
            let dc = choice.check.as_ref().map_or(0, |check| check.dc);
            self.pending_inspiration = Some(PendingInspiration {
                action: InspirationAction::Scene(choice),
                roll,
                dc: i16::from(dc),
            });
            return;
        }
        let command = if let Some(roll_index) = foresight {
            GameCommand::ChooseSceneChoiceWithForesight { choice, roll_index }
        } else {
            GameCommand::ChooseSceneChoice { choice }
        };
        self.finish_story_choice(command);
    }

    pub(in crate::app) fn finish_story_choice(&mut self, command: GameCommand) {
        let events = self.engine.dispatch_interactive(command);
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if events
            .iter()
            .any(|event| matches!(event, storyforge_core::GameEvent::CommandRejected { .. }))
        {
            return;
        }
        let _ = self.persist_save();
    }

    /// Returns the number of visible choices for the current tab.
    ///
    /// When a campaign is loaded, the count comes from the active scene's
    /// choices. Otherwise no choices are available.
    pub(in crate::app) fn visible_choice_count(&self) -> usize {
        self.visible_choices().len()
    }

    /// Returns choices whose visibility conditions are satisfied by game state.
    pub(crate) fn visible_choices(&self) -> Vec<&storyforge_content::ChoiceDefinition> {
        let state = self.engine.state();
        self.active_scene().map_or_else(Vec::new, |scene| {
            let skip = (self.settings.preference(&scene.content_tags) == ContentPreference::Skip)
                .then_some(scene.skip_choice.as_ref())
                .flatten();
            scene
                .choices
                .iter()
                .filter(|choice| {
                    skip.is_none_or(|id| choice.id == *id)
                        && !choice.hidden
                        && choice.condition.as_ref().is_none_or(|condition| {
                            scene_condition_matches_with_relationships(
                                state,
                                condition,
                                &self.engine.social_rules().relationships,
                            )
                        })
                })
                .collect()
        })
    }
}
