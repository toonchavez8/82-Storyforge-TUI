//! Reconstruct commands from recorded magic events for validation.

use super::{MagicCommand, MagicError, MagicEvent, SpellCastResolution};

pub(super) fn command_from_magic_events(events: &[MagicEvent]) -> Result<MagicCommand, MagicError> {
    match events {
        [MagicEvent::SpellLearned { spell, source, .. }] => Ok(MagicCommand::LearnSpell {
            spell: spell.clone(),
            source: source.clone(),
        }),
        [
            MagicEvent::SpellReplaced {
                previous,
                replacement,
                source,
            },
        ] => Ok(MagicCommand::ReplaceSpell {
            previous: previous.clone(),
            replacement: replacement.clone(),
            source: source.clone(),
        }),
        [MagicEvent::PreparedSpellsChanged { current, .. }] => Ok(MagicCommand::PrepareSpells {
            spells: current.clone(),
        }),
        [
            MagicEvent::SpellSlotsRecalculated {
                character_level, ..
            },
        ] => Ok(MagicCommand::RecalculateSlots {
            character_level: *character_level,
        }),
        [MagicEvent::SpellCastResolved { resolution }]
            if resolution.slot_level.is_some() && resolution.free_cast_resource.is_none() =>
        {
            Ok(MagicCommand::CastRitual {
                spell: resolution.spell.clone(),
                character_level: resolution.character_level,
            })
        }
        [MagicEvent::SpellCastResolved { resolution }]
            if resolution.free_cast_resource.is_some() =>
        {
            cast_command_from_resolution(resolution)
        }
        [MagicEvent::SpellCastResolved { resolution }]
        | [
            MagicEvent::SpellSlotSpent { .. } | MagicEvent::TemporarySpellSlotSpent { .. },
            MagicEvent::SpellCastResolved { resolution },
        ] => cast_command_from_resolution(resolution),
        _ => Err(MagicError::InvalidEventSequence),
    }
}

fn cast_command_from_resolution(
    resolution: &SpellCastResolution,
) -> Result<MagicCommand, MagicError> {
    if resolution.fierce_spell_level_increase > 0 || resolution.resistant_spell_level_increase > 0 {
        return Ok(MagicCommand::CastSpellWithAdjustments {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            free_cast_resource: resolution.free_cast_resource.clone(),
            character_level: resolution.character_level,
            metamagic_options: resolution.metamagic_options.clone(),
            fierce_spell_level_increase: resolution.fierce_spell_level_increase,
            resistant_spell_level_increase: resolution.resistant_spell_level_increase,
        });
    }
    if let Some(resource) = &resolution.free_cast_resource {
        let cast_level = resolution
            .slot_level
            .ok_or(MagicError::InvalidEventSequence)?;
        if resolution.metamagic_options.is_empty() {
            Ok(MagicCommand::CastFreeSpell {
                spell: resolution.spell.clone(),
                resource: resource.clone(),
                cast_level,
                character_level: resolution.character_level,
            })
        } else {
            Ok(MagicCommand::CastFreeSpellWithMetamagic {
                spell: resolution.spell.clone(),
                resource: resource.clone(),
                cast_level,
                character_level: resolution.character_level,
                metamagic_options: resolution.metamagic_options.clone(),
            })
        }
    } else if resolution.metamagic_options.is_empty() {
        Ok(MagicCommand::CastSpell {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
        })
    } else {
        Ok(MagicCommand::CastSpellWithMetamagic {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
            metamagic_options: resolution.metamagic_options.clone(),
        })
    }
}
