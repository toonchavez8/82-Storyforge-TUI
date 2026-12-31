//! Confirm staged spells and dispatch their core commands.
//!
//! A staged cast is cleared only after the engine returns a resolved cast event;
//! rejected or incomplete casts retain their existing user-facing feedback.

use super::super::super::{
    App, CombatTarget, Focus, GameCommand, GameEvent, MagicEvent, Screen, SpellCastResolution,
    SpellEffect,
};

impl App {
    pub(in crate::app) fn confirm_spellbook_cast(&mut self) {
        self.confirm_spellbook_cast_with_foresight(None);
    }

    pub(in crate::app) fn spellbook_foresight_available(
        &self,
        target: CombatTarget,
        resolution: &SpellCastResolution,
    ) -> bool {
        self.engine.can_use_spell_foresight_for_target(target)
            && resolution.effects.iter().any(|effect| match effect {
                SpellEffect::DispelSpell { .. }
                | SpellEffect::DispelAllSpells
                | SpellEffect::InterruptHostileSpell { .. } => true,
                SpellEffect::RangedSpellAttack { .. } | SpellEffect::SavingThrow { .. } => {
                    target != CombatTarget::Player
                }
                _ => false,
            })
    }

    pub(in crate::app) fn spellbook_foresight_command(
        &self,
        command: GameCommand,
        resolution: &SpellCastResolution,
        roll_index: usize,
    ) -> Option<GameCommand> {
        let target = command.foresight_cast_target()?;
        if !self.spellbook_foresight_available(target, resolution) {
            return None;
        }
        Some(match command {
            GameCommand::CastSpellAtTarget {
                spell,
                slot_level,
                character_level,
                target,
            } => GameCommand::CastSpellAtTargetWithForesight {
                spell,
                slot_level,
                character_level,
                target,
                roll_index,
            },
            cast => GameCommand::CastAdjustedSpellWithForesight {
                cast: Box::new(cast),
                roll_index,
            },
        })
    }

    pub(in crate::app) fn confirm_spellbook_cast_with_foresight(
        &mut self,
        foresight: Option<usize>,
    ) {
        if !self.spellbook_cast_pending {
            return;
        }
        let resolving_reaction = self.engine.state().combat.as_ref().is_some_and(|combat| {
            combat.pending_enemy_attack.is_some() || combat.pending_enemy_spell.is_some()
        });
        let Some(spell) = self
            .spellbook_entries()
            .get(self.spellbook_selected)
            .map(|spell| spell.id.clone())
        else {
            self.spellbook_cast_pending = false;
            self.spellbook_cast_ritual = false;
            self.spellbook_cast_area_center_feet_from_player = None;
            return;
        };
        let resolution = match self.spellbook_cast_preview() {
            Ok(resolution) if !resolution.effects.is_empty() => resolution,
            Ok(_) => {
                self.creation_message =
                    Some("This spell has no implemented effect to resolve yet.".to_owned());
                return;
            }
            Err(reason) => {
                self.creation_message = Some(reason);
                return;
            }
        };
        let command = self.spellbook_cast_command(spell, &resolution);
        let command = if let Some(roll_index) = foresight {
            let Some(command) = self.spellbook_foresight_command(command, &resolution, roll_index)
            else {
                return;
            };
            command
        } else {
            command
        };
        let events = self.dispatch_spellbook_command(command);
        let rejection = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            GameEvent::Magic(magic_events) => magic_events.iter().find_map(|magic_event| {
                if let MagicEvent::MagicCommandRejected { reason } = magic_event {
                    Some(reason.clone())
                } else {
                    None
                }
            }),
            _ => None,
        });
        if let Some(reason) = rejection {
            self.creation_message = Some(reason);
            return;
        }
        let cast_resolved = events.iter().any(|event| match event {
            GameEvent::TargetedSpellCast(_)
            | GameEvent::CombatSpellCastingChecked {
                delayed: Some(_), ..
            } => true,
            GameEvent::Magic(magic_events) => magic_events
                .iter()
                .any(|magic_event| matches!(magic_event, MagicEvent::SpellCastResolved { .. })),
            _ => false,
        });
        if !cast_resolved {
            self.creation_message = Some("The spell did not resolve.".to_owned());
            return;
        }
        self.spellbook_cast_pending = false;
        self.spellbook_cast_ritual = false;
        self.spellbook_cast_area_center_feet_from_player = None;
        self.spellbook_cast_condition = None;
        self.spellbook_cast_held_object = None;
        self.spellbook_cast_drop_direction = None;
        self.spellbook_metamagic_selection_open = false;
        self.spellbook_cast_metamagic_options.clear();
        self.spellbook_cast_fierce_spell_level_increase = 0;
        self.spellbook_cast_resistant_spell_level_increase = 0;
        self.spellbook_multi_targets.clear();
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        if resolving_reaction
            && self
                .engine
                .state()
                .combat
                .as_ref()
                .is_none_or(|combat| combat.pending_enemy_attack.is_none())
        {
            self.screen = Screen::Story;
            self.select_focus(Focus::Actions);
        }
        self.creation_message = match self.persist_save() {
            Ok(()) => Some(self.spell_cast_success_message(&events, resolving_reaction)),
            Err(error) => Some(format!("Spell cast succeeded, but save failed: {error}")),
        };
    }
}
