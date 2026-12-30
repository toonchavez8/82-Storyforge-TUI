//! Check condition tags, spell wards, and dispel selection.

use super::{
    ChaCha8Rng, CombatCondition, CombatTarget, DiceRoll, DispelCandidate, GameState,
    RulesetCatalog, SpellEffectResolutionContext, combat_conditions, proficiency_bonus,
    roll_spell_effect,
};

pub(super) fn condition_has_tag(
    ruleset_catalog: &RulesetCatalog,
    condition_id: &crate::ContentId,
    tag: crate::ConditionTag,
) -> bool {
    ruleset_catalog
        .conditions
        .iter()
        .find(|condition| condition.id == *condition_id)
        .is_some_and(|condition| condition.tags.contains(&tag))
}

/// Check whether an active condition prevents an incoming Charmed condition.
///
/// Immunity is evaluated from the event's previous condition snapshot so live
/// spell planning and replay use the same deterministic rule.
pub(super) fn condition_application_is_immune(
    ruleset_catalog: &RulesetCatalog,
    active_conditions: &[CombatCondition],
    target: CombatTarget,
    incoming_condition: &crate::ContentId,
) -> bool {
    if !condition_has_tag(
        ruleset_catalog,
        incoming_condition,
        crate::ConditionTag::Charmed,
    ) {
        return false;
    }

    active_conditions.iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && condition_has_tag(
                ruleset_catalog,
                &active.condition,
                crate::ConditionTag::ImmuneToCharmed,
            )
    })
}

pub(super) fn active_spell_attack_ward(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    spell_level: u8,
) -> Result<Option<(crate::ContentId, u8)>, String> {
    if target != CombatTarget::Player {
        return Ok(None);
    }
    let Some(active) = combat_conditions(state).iter().find(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && condition_has_tag(
                ruleset_catalog,
                &active.condition,
                crate::ConditionTag::LowLevelSpellAttackWard,
            )
    }) else {
        return Ok(None);
    };
    let level = state
        .character
        .as_ref()
        .map(crate::CharacterAggregate::total_level)
        .or_else(|| {
            state
                .player_character
                .as_ref()
                .map(|character| character.level)
        });
    let Some(level) = level else {
        return Ok(None);
    };
    let proficiency_bonus = u8::try_from(proficiency_bonus(level))
        .map_err(|_| "character proficiency bonus is outside the supported range".to_owned())?;
    if spell_level > proficiency_bonus / 2 {
        return Ok(None);
    }
    Ok(Some((active.condition.clone(), proficiency_bonus)))
}

pub(super) fn has_active_feature(state: &GameState, feature: Option<&crate::ContentId>) -> bool {
    feature.is_some_and(|feature| {
        state
            .character
            .as_ref()
            .is_some_and(|character| character.features.contains(feature))
    })
}

pub(super) fn select_dispel_candidate<'a>(
    candidates: &'a [DispelCandidate],
    previous: &[CombatCondition],
    context: &SpellEffectResolutionContext<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(Option<&'a DispelCandidate>, Option<DiceRoll>), String> {
    if let Some(selected_condition) = context.condition_to_remove {
        let selected_spell = previous
            .iter()
            .find(|active| {
                active.target == context.target && active.condition == *selected_condition
            })
            .and_then(|active| active.source_spell.as_ref())
            .ok_or_else(|| {
                "the selected effect is not an active spell on the chosen target".to_owned()
            })?;
        let candidate = candidates
            .iter()
            .find(|candidate| candidate.source_spell == *selected_spell)
            .ok_or_else(|| "the selected effect cannot be ended by this spell".to_owned())?;
        return Ok((Some(candidate), None));
    }

    match candidates {
        [] => Ok((None, None)),
        [candidate] => Ok((Some(candidate), None)),
        _ => {
            let sides = u8::try_from(candidates.len())
                .map_err(|_| "too many active spells to select randomly".to_owned())?;
            let selection_roll = roll_spell_effect(
                context,
                "spell selection",
                &[crate::DiceGroup { count: 1, sides }],
                0,
                rng,
            )?;
            let index = usize::try_from(selection_roll.total.saturating_sub(1))
                .map_err(|_| "spell selection roll is out of range".to_owned())?;
            Ok((Some(&candidates[index]), Some(selection_roll)))
        }
    }
}
