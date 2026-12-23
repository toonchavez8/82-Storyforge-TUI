//! Apply and validate dispel snapshots.

use super::super::{
    CastingCheckContext, CombatCondition, CombatTarget, DiceRoll, GameState, RulesetCatalog,
    SpellEffectApplication, active_dispel_candidates, conditions_after_spell_dispel,
    has_active_feature, reconcile_temporary_exhaustion, tagged_spell_dispel_snapshot,
    validate_casting_check, validate_effect_roll,
};

pub(in crate::engine) fn apply_all_spell_dispels(
    state: &mut GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    cast_level: u8,
    mut check_context: CastingCheckContext,
    attempts: &[SpellEffectApplication],
) -> Result<(), String> {
    if !(1..=9).contains(&cast_level) {
        return Err("dispel cast level is outside the supported range".to_owned());
    }
    let conditions = &state
        .combat
        .as_ref()
        .ok_or_else(|| "dispel effects require an active duel".to_owned())?
        .conditions;
    let candidates = active_dispel_candidates(conditions, ruleset, target, false, None);
    if attempts.len() != candidates.len() {
        return Err("dispel results must cover every ongoing spell on the target".to_owned());
    }
    let mut projected = state.clone();
    for (candidate, attempt) in candidates.iter().zip(attempts) {
        let SpellEffectApplication::DispelResolved {
            target: actual_target,
            condition,
            source_spell,
            source_spell_level,
            cast_spell_level,
            selection_roll,
            check,
            dc,
            dispelled,
            previous,
            current,
        } = attempt
        else {
            return Err("dispel result has an unexpected effect".to_owned());
        };
        if *actual_target != target
            || *cast_spell_level != cast_level
            || source_spell.as_ref() != Some(&candidate.source_spell)
            || selection_roll.is_some()
        {
            return Err("dispel result does not match the ordered spell list".to_owned());
        }
        apply_dispel_spell_effect(
            &mut projected,
            ruleset,
            target,
            1,
            false,
            None,
            None,
            cast_level,
            check_context,
            condition.as_ref(),
            source_spell.as_ref(),
            *source_spell_level,
            None,
            check.as_ref(),
            *dc,
            *dispelled,
            previous,
            current,
        )?;
        if check.is_some() {
            check_context.foresight_roll_used = false;
        }
    }
    *state = projected;
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "dispel replay validates selection, slot comparison, check, and condition snapshots together"
)]
pub(in crate::engine) fn apply_dispel_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    automatic_spell_level: u8,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
    automatic_success_feature: Option<&crate::ContentId>,
    cast_spell_level: u8,
    check_context: CastingCheckContext,
    condition: Option<&crate::ContentId>,
    source_spell: Option<&crate::ContentId>,
    source_spell_level: Option<u8>,
    selection_roll: Option<&DiceRoll>,
    check: Option<&DiceRoll>,
    dc: Option<u8>,
    dispelled: bool,
    previous: &[CombatCondition],
    current: &[CombatCondition],
) -> Result<(), String> {
    if !(automatic_spell_level..=9).contains(&cast_spell_level) {
        return Err("dispel cast level is outside the spell's supported range".to_owned());
    }
    let candidates = active_dispel_candidates(
        previous,
        ruleset_catalog,
        target,
        excludes_transfiguration,
        required_school,
    );
    let selected_candidate = match (condition, source_spell, source_spell_level) {
        (None, None, None) if candidates.is_empty() => {
            if selection_roll.is_some() || check.is_some() || dc.is_some() || dispelled {
                return Err("empty dispel snapshot contains a selected spell or check".to_owned());
            }
            None
        }
        (Some(condition), Some(source_spell), Some(source_spell_level)) => {
            if !previous.iter().any(|active| {
                active.target == target
                    && active.condition == *condition
                    && active.source_spell.as_ref() == Some(source_spell)
            }) {
                return Err("dispel selection does not identify an active spell effect".to_owned());
            }
            let candidate = candidates
                .iter()
                .find(|candidate| candidate.source_spell == *source_spell)
                .ok_or_else(|| "dispel selection is not eligible for this spell".to_owned())?;
            if candidate.source_spell_level != source_spell_level {
                return Err("dispel source level does not match the active spell effect".to_owned());
            }
            if let Some(roll) = selection_roll {
                let sides = u8::try_from(candidates.len())
                    .map_err(|_| "too many active spells to select randomly".to_owned())?;
                if candidates.len() < 2 {
                    return Err("dispel selection roll was recorded without a choice".to_owned());
                }
                validate_effect_roll(roll, &[crate::DiceGroup { count: 1, sides }], 0)?;
                let index = usize::try_from(roll.total.saturating_sub(1))
                    .map_err(|_| "spell selection roll is out of range".to_owned())?;
                if candidates.get(index) != Some(candidate) {
                    return Err("dispel selection roll does not match the chosen spell".to_owned());
                }
            }
            Some(candidate)
        }
        _ => return Err("dispel snapshot has incomplete spell selection data".to_owned()),
    };

    let expected_current = if let Some(candidate) = selected_candidate {
        let automatic_success = candidate.source_spell_level > cast_spell_level
            && has_active_feature(state, automatic_success_feature);
        if candidate.source_spell_level <= cast_spell_level || automatic_success {
            if check.is_some() || dc.is_some() || !dispelled {
                return Err("automatic dispel snapshot contains an invalid check".to_owned());
            }
        } else {
            let expected_dc = 10_u8.saturating_add(candidate.source_spell_level);
            let check = check.ok_or_else(|| "dispel check roll is missing".to_owned())?;
            validate_casting_check(state, ruleset_catalog, check_context, check)?;
            if dc != Some(expected_dc) || dispelled != (check.total >= i16::from(expected_dc)) {
                return Err(
                    "dispel check snapshot does not match the active spell level".to_owned(),
                );
            }
        }
        if dispelled {
            conditions_after_spell_dispel(
                previous,
                ruleset_catalog,
                target,
                &candidate.source_spell,
            )
        } else {
            previous.to_vec()
        }
    } else {
        previous.to_vec()
    };
    let Some(combat) = state.combat.as_mut() else {
        return Err("dispel effects require an active duel".to_owned());
    };
    if combat.conditions != previous || expected_current != current {
        return Err("dispel snapshot does not match combat state".to_owned());
    }
    combat.conditions = current.to_vec();
    reconcile_temporary_exhaustion(combat);
    Ok(())
}

pub(in crate::engine) fn apply_tagged_spell_dispel_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    tag: crate::ConditionTag,
    removed_spells: &[crate::ContentId],
    previous: &[CombatCondition],
    current: &[CombatCondition],
) -> Result<(), String> {
    let (expected_removed_spells, expected_current) =
        tagged_spell_dispel_snapshot(previous, ruleset_catalog, target, tag);
    let Some(combat) = state.combat.as_mut() else {
        return Err("defensive dispel effects require an active duel".to_owned());
    };
    if combat.conditions != previous
        || expected_removed_spells != removed_spells
        || expected_current != current
    {
        return Err("defensive dispel snapshot does not match combat state".to_owned());
    }
    combat.conditions = current.to_vec();
    reconcile_temporary_exhaustion(combat);
    Ok(())
}
