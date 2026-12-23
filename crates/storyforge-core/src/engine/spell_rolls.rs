//! Resolve spell dice, healing, and casting ability modifiers.

use super::{
    ChaCha8Rng, DiceRoll, DiceRollRequest, GameState, RulesetCatalog, SpellEffectResolutionContext,
    ability_modifier, configured_ability_modifier, derive_current_character, roll_dice,
};

pub(super) fn validate_target_hp_threshold(
    current: i32,
    maximum: i32,
    at_most_percent: Option<u8>,
) -> Result<(), String> {
    if let Some(percent) = at_most_percent
        && i64::from(current) * 100 > i64::from(maximum) * i64::from(percent)
    {
        return Err(format!(
            "this healing spell can target only a creature at or below {percent}% of its hit point maximum"
        ));
    }
    Ok(())
}

pub(super) fn spellcasting_ability_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<i16, String> {
    let derived = derive_current_character(state, ruleset)?;
    if let Some(character) = state.character.as_ref() {
        let casting_ability = character.spellcasting.casting_ability.as_ref().or_else(|| {
            match character.extensions.get("core.casting_ability") {
                Some(crate::RuleValue::Id(ability)) => Some(ability),
                _ => None,
            }
        });
        if let Some(ability) = casting_ability {
            if let Some(value) = derived
                .as_ref()
                .and_then(|derived| derived.ability_modifiers.get(ability))
            {
                return i16::try_from(*value).map_err(|_| {
                    format!("derived modifier for `{ability}` exceeds the supported range")
                });
            }
            let score = character.abilities.get(ability).copied().ok_or_else(|| {
                format!("spellcasting ability `{ability}` has no source ability score")
            })?;
            return i16::try_from((i32::from(score) - 10).div_euclid(2)).map_err(|_| {
                "spellcasting ability modifier exceeds the supported range".to_owned()
            });
        }
    }
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "spellcasting ability modifier requires a player character".to_owned())?;
    let ability = player.spellcasting.casting_ability;
    Ok(configured_ability_modifier(derived.as_ref(), ability)?
        .unwrap_or_else(|| i16::from(ability_modifier(player.abilities.get(ability)))))
}

pub(super) fn spellcasting_ability_modifier_for_resolution(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
) -> Result<i16, String> {
    context.casting_ability_modifier_override.map_or_else(
        || spellcasting_ability_modifier(state, context.ruleset_catalog),
        Ok,
    )
}

pub(super) fn healing_ability_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<i16, String> {
    spellcasting_ability_modifier(state, ruleset)
}

pub(super) fn roll_spell_effect(
    context: &SpellEffectResolutionContext<'_>,
    label: &str,
    dice: &[crate::DiceGroup],
    modifier: i16,
    rng: &mut ChaCha8Rng,
) -> Result<DiceRoll, String> {
    let maximum = dice.iter().try_fold(0i16, |total, group| {
        let group_maximum = i16::from(group.count).checked_mul(i16::from(group.sides))?;
        total.checked_add(group_maximum)
    });
    if maximum
        .and_then(|maximum| maximum.checked_add(modifier))
        .is_none()
    {
        return Err("spell effect roll exceeds the supported range".to_owned());
    }
    let spell_title = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or_else(
            || context.resolution.spell.to_string(),
            |spell| spell.title.clone(),
        );
    let request = DiceRollRequest {
        label: format!("{spell_title} {label}"),
        dice: dice.to_vec(),
        modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    if dice.is_empty() {
        return Ok(DiceRoll {
            request,
            dice: Vec::new(),
            total: modifier,
        });
    }
    roll_dice(rng, &request).ok_or_else(|| {
        format!(
            "the {label} for spell `{}` could not be rolled",
            context.resolution.spell
        )
    })
}
