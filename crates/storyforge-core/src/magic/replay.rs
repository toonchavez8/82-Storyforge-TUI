//! Apply validated magic events to spellcasting state.

use super::{CharacterSpellcasting, MagicEvent};

/// Applies already validated magic events in their recorded order.
pub fn apply_magic_events(state: &mut CharacterSpellcasting, events: &[MagicEvent]) {
    for event in events {
        match event {
            MagicEvent::SpellLearned { spell, bonus, .. } => {
                if !state.known_spells.contains(spell) {
                    state.known_spells.push(spell.clone());
                }
                if *bonus && !state.bonus_spells.contains(spell) {
                    state.bonus_spells.push(spell.clone());
                }
            }
            MagicEvent::SpellReplaced {
                previous,
                replacement,
                ..
            } => {
                if let Some(index) = state
                    .known_spells
                    .iter()
                    .position(|spell| spell == previous)
                {
                    state.known_spells[index] = replacement.clone();
                }
                state.bonus_spells.retain(|spell| spell != previous);
                state.prepared_spells.retain(|spell| spell != previous);
            }
            MagicEvent::PreparedSpellsChanged { current, .. } => {
                state.prepared_spells.clone_from(current);
            }
            MagicEvent::SpellSlotsRecalculated { current, .. } => {
                state.slots.clone_from(current);
            }
            MagicEvent::SpellSlotSpent { level, current, .. } => {
                if let Some(slot) = state.slots.get_mut(level) {
                    slot.current = *current;
                }
            }
            MagicEvent::TemporarySpellSlotSpent { level, current, .. } => {
                if *current == 0 {
                    state.temporary_slots.remove(level);
                } else {
                    state.temporary_slots.insert(*level, *current);
                }
            }
            MagicEvent::SpellCastResolved { .. } | MagicEvent::MagicCommandRejected { .. } => {}
        }
    }
}
