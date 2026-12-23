//! Apply resource and story effects and attach pending damage.

use super::super::{
    CombatCondition, CombatTarget, DiceRoll, GameState, validate_character_resource,
};

pub(in crate::engine) fn attach_pending_damage(
    conditions: &mut [CombatCondition],
    target: CombatTarget,
    condition: &crate::ContentId,
    damage: Option<&crate::SpellDelayedDamage>,
    half_damage: bool,
) {
    let Some(damage) = damage else {
        return;
    };
    if let Some(active) = conditions
        .iter_mut()
        .find(|active| active.target == target && active.condition == *condition)
    {
        active.pending_damage = Some(crate::PendingCombatDamage {
            damage: damage.clone(),
            half_damage,
        });
    }
}

pub(in crate::engine) fn apply_resource_spell_effect(
    state: &mut GameState,
    resource: &crate::ContentId,
    amount: u16,
    previous: crate::CharacterResource,
    current: crate::CharacterResource,
) -> Result<(), String> {
    validate_character_resource(previous)?;
    validate_character_resource(current)?;
    let Some(character) = state.character.as_mut() else {
        return Err("resource effects require a ruleset-aware character".to_owned());
    };
    let Some(actual_previous) = character.resources.get(resource).copied() else {
        return Err(format!(
            "resource `{resource}` is not available to the character"
        ));
    };
    let expected = crate::CharacterResource {
        current: actual_previous
            .current
            .saturating_add(i32::from(amount))
            .min(actual_previous.maximum),
        maximum: actual_previous.maximum,
    };
    if actual_previous != previous || expected != current {
        return Err("resource restoration snapshot does not match character state".to_owned());
    }
    character.resources.insert(resource.clone(), current);
    Ok(())
}

pub(in crate::engine) fn apply_scene_flag_spell_effect(
    state: &mut GameState,
    key: &str,
    value: i32,
    add: bool,
    previous: Option<i32>,
    current: i32,
) -> Result<(), String> {
    let actual_previous = state.flags.get(key).copied();
    let expected = if add {
        actual_previous
            .unwrap_or_default()
            .checked_add(value)
            .ok_or_else(|| format!("spell effect overflows story flag `{key}`"))?
    } else {
        value
    };
    if actual_previous != previous || expected != current {
        return Err("story-flag snapshot does not match the current value".to_owned());
    }
    state.flags.insert(key.to_owned(), current);
    Ok(())
}

pub(in crate::engine) fn validate_effect_roll(
    roll: &DiceRoll,
    expected_dice: &[crate::DiceGroup],
    modifier: i16,
) -> Result<(), String> {
    let expected_count = expected_dice
        .iter()
        .try_fold(0usize, |total, group| {
            total.checked_add(usize::from(group.count))
        })
        .ok_or_else(|| "spell effect dice count exceeds the supported range".to_owned())?;
    let valid_faces = roll.dice.len() == expected_count
        && roll.request.dice == *expected_dice
        && roll.request.modifier == modifier
        && roll.request.mode == crate::RollMode::Normal
        && roll.request.drop_lowest == 0
        && roll.request.drop_highest == 0
        && roll
            .dice
            .iter()
            .zip(
                expected_dice
                    .iter()
                    .flat_map(|group| std::iter::repeat_n(group, usize::from(group.count))),
            )
            .all(|(die, group)| {
                die.sides == group.sides && (1..=group.sides).contains(&die.value) && die.kept
            });
    if !valid_faces {
        return Err("spell effect roll does not match its dice definition".to_owned());
    }
    let total = roll
        .dice
        .iter()
        .filter(|die| die.kept)
        .try_fold(i32::from(modifier), |sum, die| {
            sum.checked_add(i32::from(die.value))
        })
        .ok_or_else(|| "spell effect roll total exceeds the supported range".to_owned())?;
    if i32::from(roll.total) != total {
        return Err("spell effect roll total does not match its dice".to_owned());
    }
    Ok(())
}
