//! Shared rules for spellcasting ability checks and Foresight replacements.

use super::{
    CastingCheckContext, Cell, ChaCha8Rng, CombatTarget, DiceRoll, GameState, RulesetCatalog,
    SpellEffectResolutionContext, apply_exhaustion_d20_penalty, apply_exhaustion_roll_mode,
    armor_impairs_ability, condition_check_mode, exhaustion_effects_for_target, foresight_combat,
    roll_spell_effect, saving_throw_ability, spellcasting_ability_modifier, validate_attack_roll,
};

pub(super) fn roll_casting_check(
    context: &SpellEffectResolutionContext<'_>,
    label: &str,
    modifier: i16,
    mode: crate::RollMode,
    rng: &mut ChaCha8Rng,
) -> Result<DiceRoll, String> {
    let foresight = if context.use_player_casting_features {
        context.foresight_roll.and_then(Cell::take)
    } else {
        None
    };
    if foresight.is_none() && mode == crate::RollMode::Normal {
        return roll_spell_effect(
            context,
            label,
            &[crate::DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            rng,
        );
    }
    let title = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or_else(
            || context.resolution.spell.to_string(),
            |spell| spell.title.clone(),
        );
    foresight_combat::roll(rng, &format!("{title} {label}"), modifier, mode, foresight)
        .map(|(roll, _)| roll)
        .ok_or_else(|| format!("the {label} could not be rolled"))
}

pub(super) fn validate_casting_check(
    state: &GameState,
    ruleset: &RulesetCatalog,
    context: CastingCheckContext,
    check: &DiceRoll,
) -> Result<(), String> {
    let (modifier, mode) =
        casting_check_parameters(state, ruleset, context.use_player_casting_features)?;
    let mode = if context.foresight_roll_used && check.request.mode == crate::RollMode::Normal {
        crate::RollMode::Normal
    } else {
        mode
    };
    if check.request.d20_floor.is_some() {
        return Err("casting check has an unexpected die floor".to_owned());
    }
    validate_attack_roll(check, modifier, mode)
        .map_err(|_| "casting check does not match its casting ability".to_owned())
}

pub(super) fn casting_check_parameters(
    state: &GameState,
    ruleset: &RulesetCatalog,
    use_player_casting_features: bool,
) -> Result<(i16, crate::RollMode), String> {
    let modifier = spellcasting_ability_modifier(state, ruleset)?;
    if !use_player_casting_features {
        return Ok((modifier, crate::RollMode::Normal));
    }
    let casting_ability = state.character.as_ref().and_then(|character| {
        character.spellcasting.casting_ability.as_ref().or_else(|| {
            match character.extensions.get("core.casting_ability") {
                Some(crate::RuleValue::Id(ability)) => Some(ability),
                _ => None,
            }
        })
    });
    let ability = match casting_ability {
        Some(id) => saving_throw_ability(id),
        None => state
            .player_character
            .as_ref()
            .map(|player| player.spellcasting.casting_ability),
    };
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Player);
    let mode = ability.map_or(
        apply_exhaustion_roll_mode(crate::RollMode::Normal, exhaustion, true),
        |ability| {
            condition_check_mode(
                state,
                ruleset,
                ability,
                crate::RollMode::Normal,
                armor_impairs_ability(state, ruleset, ability)
                    || exhaustion.attack_and_save_disadvantage
                    || exhaustion.ability_check_disadvantage,
            )
        },
    );
    Ok((apply_exhaustion_d20_penalty(modifier, exhaustion)?, mode))
}
