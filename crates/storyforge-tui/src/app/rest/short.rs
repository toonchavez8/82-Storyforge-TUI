//! Short-rest recovery and spell exchange workflows.

use super::super::{
    App, BTreeMap, ContentId, GameCommand, GameEvent, Screen, SpellDefinition, UiAction,
};

/// Unsaved choices for the current short-rest workflow.
#[derive(Debug, Clone)]
pub(crate) struct ShortRestDraft {
    return_to: Screen,
    pub(crate) selected: usize,
    pub(crate) hit_dice: u8,
    pub(crate) slots: BTreeMap<u8, u8>,
    pub(crate) mode: ShortRestMode,
    pub(crate) exchange: Option<storyforge_core::ShortRestSpellExchange>,
    previous_spell: Option<ContentId>,
}

/// The current step of a short-rest spell exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShortRestMode {
    /// Select Hit Dice and slot recovery.
    Rest,
    /// Select a prepared spell to replace.
    PreviousSpell,
    /// Select the new prepared spell.
    ReplacementSpell,
}

impl App {
    pub(in crate::app) fn begin_short_rest(&mut self) {
        if self.engine.state().short_rest_hit_dice_spent.is_none()
            && self.engine.short_rest_slot_recovery_options().is_none()
            && self.engine.short_rest_hit_dice_options().is_none()
            && self.engine.short_rest_spell_exchanges().is_empty()
        {
            self.dispatch_world_command(GameCommand::ShortRest);
            return;
        }
        self.short_rest = Some(ShortRestDraft {
            return_to: self.screen,
            selected: 0,
            hit_dice: self.engine.state().short_rest_hit_dice_spent.unwrap_or(0),
            slots: BTreeMap::new(),
            mode: ShortRestMode::Rest,
            exchange: None,
            previous_spell: None,
        });
        self.creation_message = None;
        self.screen = Screen::ShortRest;
    }

    pub(in crate::app) fn update_short_rest(&mut self, action: UiAction) {
        if self
            .short_rest
            .as_ref()
            .is_some_and(|draft| draft.mode != ShortRestMode::Rest)
        {
            self.update_short_rest_exchange(action);
            return;
        }
        if self.handle_short_rest_navigation(action) {
            return;
        }
        let hit_dice = self.engine.short_rest_hit_dice_choices();
        let can_exchange = !self.engine.short_rest_spell_exchanges().is_empty();
        let levels: Vec<_> = self
            .engine
            .short_rest_slot_recovery_options()
            .map(|options| options.available.keys().copied().collect())
            .unwrap_or_default();
        let offset = hit_dice.len();
        let exchange_row = levels.len() + offset;
        let rows = exchange_row + usize::from(can_exchange);
        if rows == 0 {
            return;
        }
        if action == UiAction::Confirm
            && let Some(die) = self
                .short_rest
                .as_ref()
                .and_then(|draft| hit_dice.get(draft.selected))
        {
            self.spend_short_rest_hit_die(die.sides);
            return;
        }
        let Some(draft) = self.short_rest.as_mut() else {
            return;
        };
        match action {
            UiAction::MoveUp => draft.selected = draft.selected.saturating_sub(1),
            UiAction::MoveDown => {
                draft.selected = (draft.selected + 1).min(rows - 1);
            }
            UiAction::Confirm => {
                if can_exchange && draft.selected == exchange_row {
                    draft.mode = ShortRestMode::PreviousSpell;
                    draft.selected = 0;
                    self.creation_message = None;
                } else if let Some(&level) = draft
                    .selected
                    .checked_sub(offset)
                    .and_then(|index| levels.get(index))
                {
                    let mut slots = draft.slots.clone();
                    let count = slots.entry(level).or_default();
                    *count = count.saturating_add(1);
                    match self.engine.preview_short_rest_slot_recovery(&slots) {
                        Ok(()) => {
                            draft.slots = slots;
                            self.creation_message = None;
                        }
                        Err(reason) => self.creation_message = Some(reason),
                    }
                }
            }
            UiAction::RemoveSelection => {
                if can_exchange && draft.selected == exchange_row {
                    draft.exchange = None;
                } else if draft.selected < offset {
                    return;
                } else if let Some(&level) = draft
                    .selected
                    .checked_sub(offset)
                    .and_then(|index| levels.get(index))
                    && let Some(count) = draft.slots.get_mut(&level)
                {
                    *count -= 1;
                    if *count == 0 {
                        draft.slots.remove(&level);
                    }
                }
                self.creation_message = None;
            }
            UiAction::ContextAction if can_exchange => {
                draft.mode = ShortRestMode::PreviousSpell;
                draft.selected = 0;
                self.creation_message = None;
            }
            _ => {}
        }
    }

    pub(in crate::app) fn handle_short_rest_navigation(&mut self, action: UiAction) -> bool {
        match action {
            UiAction::ShortRest => self.finish_short_rest(),
            UiAction::Back if self.engine.state().short_rest_hit_dice_spent.is_some() => {
                self.creation_message = Some("Finish the current short rest first.".into());
            }
            UiAction::Back => {
                if let Some(draft) = &self.short_rest {
                    self.screen = draft.return_to;
                }
                self.short_rest = None;
                self.creation_message = None;
            }
            UiAction::Quit => self.should_quit = true,
            _ => return false,
        }
        true
    }

    pub(in crate::app) fn spend_short_rest_hit_die(&mut self, sides: u8) {
        let events = self
            .engine
            .dispatch_interactive(GameCommand::SpendShortRestHitDieOf { sides });
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason),
            _ => None,
        }) {
            self.creation_message = Some(reason.clone());
            return;
        }
        if let Some(draft) = &mut self.short_rest {
            draft.hit_dice = self.engine.state().short_rest_hit_dice_spent.unwrap_or(0);
            draft.selected = 0;
        }
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = events.iter().find_map(|event| match event {
            GameEvent::ShortRestHitDieSpent {
                roll,
                rerolls,
                previous_hp,
                current_hp,
                ..
            } => {
                let result = rerolls.first().map_or_else(
                    || format!("Rolled {}", roll.total),
                    |reroll| {
                        format!(
                            "Rolled {}, rerolled {}, used {}",
                            roll.total,
                            reroll.roll.total,
                            roll.total.max(reroll.roll.total)
                        )
                    },
                );
                Some(format!(
                    "{result}. Hit points {previous_hp} → {current_hp}."
                ))
            }
            _ => None,
        });
        if let Err(error) = self.persist_save() {
            self.creation_message = Some(format!("Saving failed: {error}"));
        }
    }

    pub(in crate::app) fn finish_short_rest(&mut self) {
        let Some(draft) = self.short_rest.as_ref() else {
            return;
        };
        let command = if let Some(exchange) = &draft.exchange {
            GameCommand::ShortRestWithSpellExchange {
                exchange: exchange.clone(),
                hit_dice: 0,
                slots: draft.slots.clone(),
            }
        } else if draft.slots.is_empty() {
            GameCommand::ShortRest
        } else {
            GameCommand::ShortRestWithSlotRecovery {
                slots: draft.slots.clone(),
            }
        };
        let events = self.engine.dispatch_interactive(command);
        if let Some(reason) = events.iter().find_map(|event| match event {
            GameEvent::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        }) {
            self.creation_message = Some(reason);
            return;
        }
        self.screen = draft.return_to;
        self.short_rest = None;
        self.record_game_rolls(&events);
        self.sync_character_from_engine();
        self.creation_message = self.persist_save().err().map(|error| error.to_string());
    }

    pub(crate) fn short_rest_exchange_spells(&self) -> Vec<&SpellDefinition> {
        let Some(draft) = &self.short_rest else {
            return Vec::new();
        };
        let Some(campaign) = &self.campaign else {
            return Vec::new();
        };
        let exchanges = self.engine.short_rest_spell_exchanges();
        campaign
            .ruleset
            .catalog
            .spells
            .iter()
            .filter(|spell| match draft.mode {
                ShortRestMode::PreviousSpell => exchanges.iter().any(|e| e.previous == spell.id),
                ShortRestMode::ReplacementSpell => exchanges.iter().any(|e| {
                    Some(&e.previous) == draft.previous_spell.as_ref() && e.replacement == spell.id
                }),
                ShortRestMode::Rest => false,
            })
            .collect()
    }

    pub(in crate::app) fn update_short_rest_exchange(&mut self, action: UiAction) {
        let options: Vec<_> = self
            .short_rest_exchange_spells()
            .into_iter()
            .map(|s| s.id.clone())
            .collect();
        let Some(draft) = self.short_rest.as_mut() else {
            return;
        };
        match action {
            UiAction::MoveUp => draft.selected = draft.selected.saturating_sub(1),
            UiAction::MoveDown => {
                draft.selected = (draft.selected + 1).min(options.len().saturating_sub(1));
            }
            UiAction::Back => {
                draft.mode = ShortRestMode::Rest;
                draft.previous_spell = None;
                draft.selected = 0;
            }
            UiAction::Confirm => {
                let Some(selected) = options.get(draft.selected).cloned() else {
                    return;
                };
                match draft.mode {
                    ShortRestMode::PreviousSpell => {
                        draft.previous_spell = Some(selected);
                        draft.mode = ShortRestMode::ReplacementSpell;
                    }
                    ShortRestMode::ReplacementSpell => {
                        if let Some(previous) = draft.previous_spell.take() {
                            draft.exchange = Some(storyforge_core::ShortRestSpellExchange {
                                previous,
                                replacement: selected,
                            });
                        }
                        draft.mode = ShortRestMode::Rest;
                    }
                    ShortRestMode::Rest => {}
                }
                draft.selected = 0;
            }
            UiAction::Quit => self.should_quit = true,
            _ => {}
        }
    }
}
