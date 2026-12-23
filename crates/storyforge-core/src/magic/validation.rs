//! Spell, resource, and slot progression validation.

use super::{BTreeMap, CharacterResource, ContentId, MagicError, SpellDefinition};

pub(super) fn find_spell<'a>(
    spells: &'a [SpellDefinition],
    id: &ContentId,
) -> Result<&'a SpellDefinition, MagicError> {
    spells
        .iter()
        .find(|spell| &spell.id == id)
        .ok_or_else(|| MagicError::SpellNotFound(id.clone()))
}

pub(super) fn validate_spell_definition(
    spell: &SpellDefinition,
    maximum_spell_level: u8,
) -> Result<(), MagicError> {
    let invalid_effect = !spell.has_valid_effects();
    if spell.level > maximum_spell_level || spell.level > 9 || invalid_effect {
        return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
    }
    if spell.level == 0 {
        if !spell.upcast.is_empty()
            || spell
                .cantrip_scaling
                .iter()
                .any(|scale| scale.character_level == 0)
            || spell
                .cantrip_scaling
                .windows(2)
                .any(|pair| pair[0].character_level >= pair[1].character_level)
        {
            return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
        }
    } else if !spell.cantrip_scaling.is_empty()
        || spell
            .upcast
            .iter()
            .any(|step| step.slot_level <= spell.level || step.slot_level > maximum_spell_level)
        || spell
            .upcast
            .windows(2)
            .any(|pair| pair[0].slot_level >= pair[1].slot_level)
    {
        return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
    }
    Ok(())
}

pub(super) fn validate_resource(resource: CharacterResource) -> Result<(), MagicError> {
    if resource.current < 0 || resource.maximum < 0 || resource.current > resource.maximum {
        Err(MagicError::InvalidResource)
    } else {
        Ok(())
    }
}

pub(super) fn recalculate_slot_resources(
    current: &BTreeMap<u8, CharacterResource>,
    maxima: &[u8; 9],
    maximum_spell_level: u8,
) -> Result<BTreeMap<u8, CharacterResource>, MagicError> {
    let mut next = BTreeMap::new();
    for (index, maximum) in maxima
        .iter()
        .take(usize::from(maximum_spell_level))
        .enumerate()
    {
        let level = u8::try_from(index + 1).map_err(|_| MagicError::InvalidProgression)?;
        let previous = current.get(&level).copied().unwrap_or(CharacterResource {
            current: 0,
            maximum: 0,
        });
        validate_resource(previous)?;
        let spent = previous.maximum - previous.current;
        let maximum = i32::from(*maximum);
        if maximum > 0 {
            next.insert(
                level,
                CharacterResource {
                    current: (maximum - spent).max(0),
                    maximum,
                },
            );
        }
    }
    Ok(next)
}
