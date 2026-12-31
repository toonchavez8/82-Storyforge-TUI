//! Close panels and cancel active workflows.

use super::{App, CreationCommand, Focus, GameCommand, GameEvent, Screen, UiAction};

impl App {
    pub(in crate::app) fn route_back(&mut self, action: UiAction) -> bool {
        match action {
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
                self.spellbook_multi_targets.clear();
                self.spellbook_cast_metamagic_options.clear();
                self.spellbook_cast_fierce_spell_level_increase = 0;
                self.spellbook_cast_resistant_spell_level_increase = 0;
                self.spellbook_metamagic_selection_open = false;
                self.creation_message = None;
            }

            UiAction::Back
                if self.screen == Screen::Story
                    && self.engine.state().combat.as_ref().is_some_and(|combat| {
                        combat.pending_protection_attack.is_some()
                            || combat.pending_additional_opponent_foresight.is_some()
                            || combat
                                .pending_additional_opponent_condition_foresight
                                .is_some()
                            || combat.pending_enemy_attack.is_some()
                            || combat.pending_enemy_spell.is_some()
                            || combat.pending_condition_resistance.is_some()
                            || !combat.pending_hazard_resistances.is_empty()
                    }) =>
            {
                self.decline_pending_combat_reaction();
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
            _ => return false,
        }
        true
    }

    fn decline_pending_combat_reaction(&mut self) {
        let pending_spell = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_some());
        let pending_protection = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_protection_attack.is_some());
        let pending_foresight = self
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_additional_opponent_foresight.is_some());
        let pending_condition_foresight =
            self.engine.state().combat.as_ref().is_some_and(|combat| {
                combat
                    .pending_additional_opponent_condition_foresight
                    .is_some()
            });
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
        } else if pending_protection {
            "You let the attack against your ally proceed.".to_owned()
        } else if pending_condition {
            "You let the condition remain.".to_owned()
        } else if pending_foresight {
            "The added opponent rolls its attack normally.".to_owned()
        } else if pending_condition_foresight {
            "The added opponent rolls its condition save normally.".to_owned()
        } else {
            "You take the hit.".to_owned()
        });
        if let Err(error) = self.persist_save() {
            self.creation_message =
                Some(format!("The attack resolved, but the save failed: {error}"));
        }
    }
}
