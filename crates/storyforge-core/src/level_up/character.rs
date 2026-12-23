//! Project hit points and legacy character values.

use super::{
    ChaCha8Rng, CharacterAggregate, CharacterResource, CharacterSpellcasting, ContentId, DiceGroup,
    DiceRoll, DiceRollRequest, GameState, PlayerCharacter, RulesetCatalog, SpellDefinition,
    SpellSlotState, derive_character_with_equipment, find_spell, roll_dice,
};

pub(super) fn roll_level_up_hit_die(
    hit_die: Option<u8>,
    rng: Option<&mut ChaCha8Rng>,
) -> Result<DiceRoll, String> {
    let sides = hit_die.ok_or_else(|| "this class does not use hit point rolls".to_owned())?;
    let rng = rng.ok_or_else(|| "level-up hit die requires a gameplay dice stream".to_owned())?;
    roll_dice(
        rng,
        &DiceRollRequest {
            label: "Level-up hit die".to_owned(),
            dice: vec![DiceGroup { count: 1, sides }],
            modifier: 0,
            mode: crate::RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
    )
    .ok_or_else(|| "the level-up hit die could not be rolled".to_owned())
}

pub(super) fn apply_level_up_hit_points(
    state: &GameState,
    character: &mut CharacterAggregate,
    player: Option<&mut PlayerCharacter>,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let previous = state
        .character
        .as_ref()
        .ok_or_else(|| "no character to level up".to_owned())?;
    let hp_id = ContentId::new("core.resource.hit_points").map_err(|error| error.to_string())?;
    let hp = |character| {
        derive_character_with_equipment(character, ruleset, &state.inventory, &state.equipment)
            .map_err(|error| error.to_string())?
            .resources
            .get(&hp_id)
            .copied()
            .ok_or_else(|| "class hit point progression requires the hit point resource".to_owned())
    };
    let previous_hp = hp(previous)?;
    let maximum = hp(character)?.maximum;
    let current = player
        .as_ref()
        .map_or(previous_hp.current, |player| player.hp);
    // Carry the existing damage forward. A defeated character still needs healing.
    let current = if current <= 0 {
        0
    } else {
        let missing = previous_hp.maximum.saturating_sub(current).max(0);
        maximum.saturating_sub(missing).max(0)
    };
    if let Some(player) = player {
        player.hp = current;
    }
    character
        .resources
        .insert(hp_id, CharacterResource { current, maximum });
    Ok(())
}

pub(super) fn project_legacy_level_up(
    legacy: &PlayerCharacter,
    previous_level: u8,
    current_level: u8,
    spellcasting: &CharacterSpellcasting,
    spells: &[SpellDefinition],
) -> Result<PlayerCharacter, String> {
    if legacy.level != previous_level {
        return Err("legacy and ruleset character levels do not match".to_owned());
    }
    let mut projected = legacy.clone();
    projected.level = current_level;
    if let Some(ability) = spellcasting
        .casting_ability
        .as_ref()
        .and_then(|id| match id.as_str() {
            "core.ability.strength" => Some(crate::Ability::Strength),
            "core.ability.dexterity" => Some(crate::Ability::Dexterity),
            "core.ability.constitution" => Some(crate::Ability::Constitution),
            "core.ability.intelligence" => Some(crate::Ability::Intelligence),
            "core.ability.wisdom" => Some(crate::Ability::Wisdom),
            "core.ability.charisma" => Some(crate::Ability::Charisma),
            _ => None,
        })
    {
        projected.spellcasting.casting_ability = ability;
        if projected.casting_style == crate::CastingStyle::Configured(None) {
            projected.casting_style = crate::CastingStyle::Configured(Some(ability));
        }
    }
    projected.spellcasting.known_cantrips.clear();
    projected.spellcasting.known_spells.clear();
    for spell_id in &spellcasting.known_spells {
        if find_spell(spell_id, spells)?.level == 0 {
            projected.spellcasting.known_cantrips.push(spell_id.clone());
        } else {
            projected.spellcasting.known_spells.push(spell_id.clone());
        }
    }
    projected
        .spellcasting
        .prepared_spells
        .clone_from(&spellcasting.prepared_spells);
    for (index, slot) in projected.spellcasting.slots.iter_mut().enumerate() {
        let level = u8::try_from(index + 1)
            .map_err(|_| "spell slot index exceeds the supported level range".to_owned())?;
        if let Some(resource) = spellcasting.slots.get(&level) {
            slot.maximum = u8::try_from(resource.maximum)
                .map_err(|_| format!("spell slot level {level} has an invalid maximum"))?;
            slot.remaining = u8::try_from(resource.current)
                .map_err(|_| format!("spell slot level {level} has an invalid current value"))?;
        } else {
            *slot = SpellSlotState {
                remaining: 0,
                maximum: 0,
            };
        }
    }
    Ok(projected)
}
