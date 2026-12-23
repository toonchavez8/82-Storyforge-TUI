//! Synchronizes command results and recorded rolls with the UI.

use super::{App, GameCommand, GameEvent, ItemEvent};

impl App {
    pub(in crate::app) fn dispatch_spellbook_command(
        &mut self,
        command: GameCommand,
    ) -> Vec<GameEvent> {
        if self.engine.state().combat_reaction_prompt().is_some() {
            self.dispatch_combat_reaction(command)
        } else {
            self.engine.dispatch_interactive(command)
        }
    }

    /// Mirrors authoritative combat HP into the app-level character cache.
    pub(in crate::app) fn sync_character_from_engine(&mut self) {
        if let Some(character) = &self.engine.state().player_character {
            self.character = Some(character.clone());
        }
    }

    /// Sends gameplay dice events to the shared tray after engine resolution.
    pub(in crate::app) fn record_game_rolls(&mut self, events: &[GameEvent]) {
        for event in events {
            match event {
                GameEvent::DiceRolled { roll }
                | GameEvent::ForesightCombatRollUsed { roll, .. }
                | GameEvent::ForesightSpellRollUsed { roll, .. }
                | GameEvent::CombatSpellCastingChecked { roll, .. }
                | GameEvent::CombatHostileSpellCastingChecked { roll, .. }
                | GameEvent::CharacterLeveledUp {
                    hit_point_roll: Some(roll),
                    ..
                } => self.dice_tray.record((**roll).clone()),
                GameEvent::Item(item) => {
                    if let ItemEvent::ItemUsed(resolution) = item.as_ref() {
                        self.dice_tray.record(resolution.healing.clone());
                    }
                }
                GameEvent::Crafting(crafting_event) => {
                    if let storyforge_core::CraftingEvent::CraftCompleted {
                        check: Some(check),
                        ..
                    } = crafting_event.as_ref()
                    {
                        self.dice_tray.record(check.dice.clone());
                    }
                }
                GameEvent::ExamChanged(transition) => {
                    if let Some(result) = &transition.current.result
                        && let Some(roll) = &result.check.dice
                    {
                        self.dice_tray.record(roll.clone());
                    }
                }
                GameEvent::Secret(event) => {
                    if let Some(roll) = &event.roll {
                        self.dice_tray.record(roll.clone());
                    }
                }
                GameEvent::PotionDeconstructed(result) => {
                    self.dice_tray.record(result.check.dice.clone());
                }
                GameEvent::Companion(event) => {
                    if let storyforge_core::CompanionEvent::TurnResolved(turn) = event.as_ref() {
                        for roll in [&turn.attack, &turn.effect].into_iter().flatten() {
                            self.dice_tray.record(roll.clone());
                        }
                    }
                }
                _ => {}
            }
        }
    }
}
