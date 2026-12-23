//! Resolve and validate hostile spellcasting checks.

use super::{
    Ability, ChaCha8Rng, CombatTarget, DiceRoll, GameState, RulesetCatalog, ability_name,
    combat_conditions, combat_save_roll_mode, completing_hostile_delayed_spell,
    consume_saving_throw_penalty, pending_saving_throw_penalty, roll_attack_with_mode,
    roll_saving_throw_penalty, target_saving_throw_state_with_conditions, validate_attack_roll,
    validate_saving_throw_penalty_roll,
};

pub(super) fn ability_content_id(ability: Ability) -> Result<crate::ContentId, String> {
    let id = match ability {
        Ability::Strength => "core.ability.strength",
        Ability::Dexterity => "core.ability.dexterity",
        Ability::Constitution => "core.ability.constitution",
        Ability::Intelligence => "core.ability.intelligence",
        Ability::Wisdom => "core.ability.wisdom",
        Ability::Charisma => "core.ability.charisma",
    };
    crate::ContentId::new(id).map_err(|error| error.to_string())
}

pub(super) fn hostile_spellcasting_save_requirement(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
    ruleset_catalog: &RulesetCatalog,
) -> Result<Option<(crate::ContentId, Ability, u8)>, String> {
    let spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == action.spell)
        .ok_or_else(|| {
            format!(
                "hostile spell `{}` is missing from the active ruleset",
                action.spell
            )
        })?;
    if !spell.casting.verbal_component {
        return Ok(None);
    }
    let Some(combat) = state.combat.as_ref() else {
        return Err("verbal spellcasting saves require an active duel".to_owned());
    };
    combat
        .conditions
        .iter()
        .filter(|active| active.target == CombatTarget::Enemy && active.rounds_remaining > 0)
        .find_map(|active| {
            let definition = ruleset_catalog
                .conditions
                .iter()
                .find(|definition| definition.id == active.condition)?;
            let ability = definition.tags.iter().find_map(|tag| match tag {
                crate::ConditionTag::VerbalSpellSave { ability } => Some(*ability),
                _ => None,
            })?;
            Some((active, ability))
        })
        .map(|(active, ability)| {
            active
                .save_dc
                .map(|dc| (active.condition.clone(), ability, dc))
                .ok_or_else(|| {
                    format!(
                        "verbal-spell condition `{}` is missing its captured save DC",
                        active.condition
                    )
                })
        })
        .transpose()
}

pub(super) fn resolve_hostile_spellcasting_save(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Option<crate::HostileSpellcastingSave>, Vec<DiceRoll>), String> {
    let Some((condition, ability, dc)) =
        hostile_spellcasting_save_requirement(state, action, ruleset_catalog)?
    else {
        return Ok((None, Vec::new()));
    };
    let ability_id = ability_content_id(ability)?;
    let conditions = combat_conditions(state);
    let (base_modifier, auto_failed) = target_saving_throw_state_with_conditions(
        state,
        ruleset_catalog,
        CombatTarget::Enemy,
        &ability_id,
        conditions,
    )?;
    let pending_penalty =
        pending_saving_throw_penalty(conditions, ruleset_catalog, CombatTarget::Enemy);
    let condition_title = ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == condition)
        .map_or(condition.as_str(), |definition| definition.title.as_str());
    let penalty_roll = pending_penalty
        .as_ref()
        .map(|(penalty_condition, sides)| {
            let title = ruleset_catalog
                .conditions
                .iter()
                .find(|definition| definition.id == *penalty_condition)
                .map_or(penalty_condition.as_str(), |definition| {
                    definition.title.as_str()
                });
            roll_saving_throw_penalty(
                rng,
                &format!("{title}: verbal spellcasting save penalty"),
                *sides,
            )
        })
        .transpose()?;
    let penalty_total = penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let modifier = base_modifier.checked_sub(penalty_total).ok_or_else(|| {
        "verbal spellcasting save modifier exceeds the supported range".to_owned()
    })?;
    let roll = roll_attack_with_mode(
        rng,
        &format!(
            "{condition_title}: {} save to cast a verbal spell",
            ability_name(ruleset_catalog, &ability_id)
        ),
        modifier,
        combat_save_roll_mode(
            state,
            conditions,
            ruleset_catalog,
            CombatTarget::Enemy,
            &ability_id,
        ),
    )
    .ok_or_else(|| "the verbal spellcasting save could not be rolled".to_owned())?;
    let success = !auto_failed && roll.total >= i16::from(dc);
    let penalty_condition = pending_penalty.map(|(condition, _)| condition);
    let mut rolls = Vec::with_capacity(2);
    if let Some(penalty_roll) = &penalty_roll {
        rolls.push(penalty_roll.clone());
    }
    rolls.push(roll.clone());
    Ok((
        Some(crate::HostileSpellcastingSave {
            condition,
            ability,
            roll,
            dc,
            penalty_condition,
            penalty_roll,
            success,
        }),
        rolls,
    ))
}

pub(super) fn validate_hostile_spellcasting_save(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
    save: Option<&crate::HostileSpellcastingSave>,
    ruleset_catalog: &RulesetCatalog,
) -> Result<Option<bool>, String> {
    if save.is_none() && completing_hostile_delayed_spell(state, action) {
        return Ok(None);
    }
    let Some((condition, ability, dc)) =
        hostile_spellcasting_save_requirement(state, action, ruleset_catalog)?
    else {
        return if save.is_none() {
            Ok(None)
        } else {
            Err("hostile spell includes a save without an active verbal-spell condition".to_owned())
        };
    };
    let save =
        save.ok_or_else(|| "hostile verbal spell is missing its required save".to_owned())?;
    if save.condition != condition || save.ability != ability || save.dc != dc {
        return Err("hostile verbal spell save does not match its active condition".to_owned());
    }
    let ability_id = ability_content_id(ability)?;
    let conditions = combat_conditions(state);
    let (base_modifier, auto_failed) = target_saving_throw_state_with_conditions(
        state,
        ruleset_catalog,
        CombatTarget::Enemy,
        &ability_id,
        conditions,
    )?;
    let (penalty_condition, penalty_total) = validate_saving_throw_penalty_roll(
        conditions,
        ruleset_catalog,
        CombatTarget::Enemy,
        save.penalty_roll.as_ref(),
    )?;
    if penalty_condition != save.penalty_condition {
        return Err("hostile verbal spell save has an invalid penalty snapshot".to_owned());
    }
    let modifier = base_modifier.checked_sub(penalty_total).ok_or_else(|| {
        "verbal spellcasting save modifier exceeds the supported range".to_owned()
    })?;
    let mode = combat_save_roll_mode(
        state,
        conditions,
        ruleset_catalog,
        CombatTarget::Enemy,
        &ability_id,
    );
    validate_attack_roll(&save.roll, modifier, mode)?;
    let success = !auto_failed && save.roll.total >= i16::from(dc);
    if save.success != success {
        return Err("hostile verbal spell save result does not match its roll".to_owned());
    }
    Ok(Some(success))
}

pub(super) fn consume_hostile_spellcasting_penalty(
    state: &mut GameState,
    save: Option<&crate::HostileSpellcastingSave>,
) {
    if let Some(condition) = save.and_then(|save| save.penalty_condition.as_ref()) {
        consume_saving_throw_penalty(state, CombatTarget::Enemy, condition);
    }
}
