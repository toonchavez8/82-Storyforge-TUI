//! Apply and validate condition snapshots and durations.

use super::super::{
    CombatCondition, CombatTarget, ConditionSpellSource, ContentId, GameState, RulesetCatalog,
    SpellCastSource, attach_pending_damage, capture_sustained_cast, clear_player_harmed_conditions,
    clear_sustaining_effects, concentration_slot_level_override, condition_application_is_immune,
    condition_can_live_in_world, condition_has_tag, condition_is_inside_dousing_area,
    condition_prevents_actions, expected_temporary_exhaustion_state, is_concentration_spell,
    is_dedicated_spell, reconcile_temporary_exhaustion, spell_save_dc_for_resolution,
    target_saving_throw_state,
};

#[expect(
    clippy::too_many_arguments,
    reason = "condition replay validates the target, save rule, duration, and before/after snapshot together"
)]
#[expect(
    clippy::too_many_lines,
    reason = "condition replay validates source-slot provenance and the resulting combat snapshot together"
)]
pub(in crate::engine) fn apply_condition_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
    save_timing: crate::ConditionSaveTiming,
    damage_at_target_turn_end: Option<&crate::SpellDelayedDamage>,
    half_damage: bool,
    replace_existing_duration: bool,
    cast_source: SpellCastSource<'_>,
    source_spell: Option<&crate::ContentId>,
    source_spell_level: Option<u8>,
    previous: &[CombatCondition],
    current: &[CombatCondition],
    temporary_exhaustion: Option<&crate::TemporaryExhaustionState>,
    requested_exhaustion_levels: Option<u8>,
) -> Result<(), String> {
    if let Some(source_spell) = source_spell
        && (source_spell != cast_source.spell
            || source_spell_level != Some(cast_source.resistant_level))
    {
        return Err("condition source does not match the spell cast".to_owned());
    }
    if source_spell.is_none() && source_spell_level.is_some() {
        return Err("condition source level has no source spell".to_owned());
    }
    if rounds.is_none() && (source_spell.is_some() || source_spell_level.is_some()) {
        return Err("removed conditions cannot retain a source spell".to_owned());
    }
    let concentration_slot_level = source_spell.and_then(|_| {
        current
            .iter()
            .find(|active| active.target == target && active.condition == *condition)
            .and_then(|active| active.concentration_slot_level)
    });
    if let (Some(source_spell), Some(source_spell_level), Some(slot_level)) =
        (source_spell, source_spell_level, concentration_slot_level)
        && (Some(slot_level) != cast_source.slot_level
            || Some(slot_level)
                != concentration_slot_level_override(
                    ruleset_catalog,
                    source_spell,
                    source_spell_level,
                    cast_source.slot_level,
                ))
    {
        return Err("condition concentration slot does not match the spell cast".to_owned());
    }
    let save_dc = condition_spell_save_dc(
        state,
        ruleset_catalog,
        target,
        condition,
        ends_on_save,
        cast_source.save_dc_override,
    )?;
    let sustained_cast = capture_sustained_cast(
        state,
        ruleset_catalog,
        condition,
        cast_source.spell,
        rounds.map(|_| cast_source.level),
    )?;
    let Some(combat) = state.combat.as_mut() else {
        return Err("condition effects require an active duel".to_owned());
    };
    let doused_by_active_area =
        condition_is_inside_dousing_area(combat, ruleset_catalog, target, condition);
    let mut expected = if doused_by_active_area {
        let mut expected = previous.to_vec();
        expected.retain(|active| {
            active.target != target
                || !condition_has_tag(
                    ruleset_catalog,
                    &active.condition,
                    crate::ConditionTag::ExposedFlame,
                )
        });
        expected
    } else if rounds.is_some_and(|duration| duration > 0)
        && condition_application_is_immune(ruleset_catalog, previous, target, condition)
    {
        previous.to_vec()
    } else {
        project_condition_change_with_duration_policy(
            previous,
            target,
            condition,
            rounds,
            ends_on_save,
            save_timing,
            save_dc,
            source_spell
                .zip(source_spell_level)
                .map(|(spell, level)| ConditionSpellSource {
                    spell,
                    level,
                    concentration_slot_level,
                    sustained_cast,
                }),
            replace_existing_duration,
        )
    };
    attach_pending_damage(
        &mut expected,
        target,
        condition,
        damage_at_target_turn_end,
        half_damage,
    );
    if matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) && rounds.is_some()
        && cast_source.use_player_casting_features
    {
        clear_player_harmed_conditions(
            &mut expected,
            ruleset_catalog,
            &combat.setup,
            target,
            Some(condition),
        );
    }
    let legacy_matches = if save_dc.is_some()
        && ends_on_save.is_none()
        && condition_has_tag(
            ruleset_catalog,
            condition,
            crate::ConditionTag::InspectableDisguise,
        ) {
        // Earlier casts did not capture a DC for this appearance condition.
        let mut legacy = expected.clone();
        if let Some(active) = legacy
            .iter_mut()
            .find(|active| active.target == target && active.condition == *condition)
        {
            active.save_dc = None;
        }
        legacy == current
    } else {
        false
    };
    if combat.conditions != previous || (expected != current && !legacy_matches) {
        return Err("condition snapshot does not match combat state".to_owned());
    }
    match (temporary_exhaustion, requested_exhaustion_levels) {
        (Some(temporary_exhaustion), Some(requested_levels)) => {
            if target != CombatTarget::Enemy
                || rounds.is_none()
                || temporary_exhaustion.condition != *condition
                || !current
                    .iter()
                    .any(|active| active.target == target && active.condition == *condition)
                || expected_temporary_exhaustion_state(combat, condition, requested_levels)?
                    != *temporary_exhaustion
            {
                return Err("temporary exhaustion snapshot does not match the condition".to_owned());
            }
        }
        (None, None) => {}
        _ => return Err("temporary exhaustion snapshot is incomplete".to_owned()),
    }
    let previous_temporary_exhaustion = combat.temporary_exhaustion.clone();
    combat.conditions = current.to_vec();
    if let Some(temporary_exhaustion) = temporary_exhaustion {
        let gained_levels = previous_temporary_exhaustion
            .as_ref()
            .map_or(0, |previous| {
                combat
                    .enemy_exhaustion_levels
                    .saturating_sub(previous.baseline_levels.max(previous.imposed_levels))
            });
        combat.enemy_exhaustion_levels = temporary_exhaustion
            .baseline_levels
            .max(temporary_exhaustion.imposed_levels)
            .saturating_add(gained_levels)
            .min(5);
        combat.temporary_exhaustion = Some(temporary_exhaustion.clone());
    } else {
        reconcile_temporary_exhaustion(combat);
    }
    if target == CombatTarget::Player && condition_prevents_actions(combat, target, ruleset_catalog)
    {
        clear_sustaining_effects(combat, ruleset_catalog);
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::engine) struct WorldConditionSpellChange<'a> {
    pub(in crate::engine) target: CombatTarget,
    pub(in crate::engine) condition: &'a ContentId,
    pub(in crate::engine) rounds: Option<u16>,
    pub(in crate::engine) save_timing: crate::ConditionSaveTiming,
    pub(in crate::engine) replace_existing_duration: bool,
    pub(in crate::engine) cast_source: SpellCastSource<'a>,
    pub(in crate::engine) source_spell: Option<&'a ContentId>,
    pub(in crate::engine) source_spell_level: Option<u8>,
    pub(in crate::engine) previous: &'a [CombatCondition],
    pub(in crate::engine) current: &'a [CombatCondition],
}

pub(in crate::engine) fn apply_world_condition_spell_effect(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    change: WorldConditionSpellChange<'_>,
) -> Result<(), String> {
    let WorldConditionSpellChange {
        target,
        condition,
        rounds,
        save_timing,
        replace_existing_duration,
        cast_source,
        source_spell,
        source_spell_level,
        previous,
        current,
    } = change;
    if target != CombatTarget::Player
        || !condition_can_live_in_world(ruleset_catalog, condition)
        || rounds.is_some_and(|rounds| rounds == 0)
    {
        return Err("condition is not supported in the world timeline".to_owned());
    }
    if source_spell != rounds.map(|_| cast_source.spell)
        || source_spell_level != rounds.map(|_| cast_source.resistant_level)
    {
        return Err("world condition source does not match the spell cast".to_owned());
    }
    if rounds.is_some()
        && (is_concentration_spell(ruleset_catalog, cast_source.spell, cast_source.slot_level)
            || is_dedicated_spell(ruleset_catalog, cast_source.spell))
    {
        return Err("concentration and dedicated conditions require an active duel".to_owned());
    }
    let source = rounds.map(|_| ConditionSpellSource {
        spell: cast_source.spell,
        level: cast_source.resistant_level,
        concentration_slot_level: None,
        sustained_cast: None,
    });
    let save_dc = if rounds.is_some() {
        condition_spell_save_dc(
            state,
            ruleset_catalog,
            target,
            condition,
            None,
            cast_source.save_dc_override,
        )?
    } else {
        None
    };
    let expected = if rounds.is_some_and(|duration| duration > 0)
        && condition_application_is_immune(ruleset_catalog, previous, target, condition)
    {
        previous.to_vec()
    } else {
        project_condition_change_with_duration_policy(
            previous,
            target,
            condition,
            rounds,
            None,
            save_timing,
            save_dc,
            source,
            replace_existing_duration,
        )
    };
    let Some(world) = state.world.as_mut() else {
        return Err("timed world conditions require an initialized world clock".to_owned());
    };
    let legacy_expected = if save_dc.is_some()
        && condition_has_tag(
            ruleset_catalog,
            condition,
            crate::ConditionTag::InspectableDisguise,
        ) {
        Some(project_condition_change_with_duration_policy(
            previous,
            target,
            condition,
            rounds,
            None,
            save_timing,
            None,
            source,
            replace_existing_duration,
        ))
    } else {
        None
    };
    if world.timed_conditions != previous
        || (expected != current && legacy_expected.as_deref() != Some(current))
    {
        return Err("world condition snapshot does not match the current world state".to_owned());
    }
    world.timed_conditions = current.to_vec();
    Ok(())
}

pub(in crate::engine) fn condition_spell_save_dc(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    condition: &crate::ContentId,
    ends_on_save: Option<&crate::ContentId>,
    override_dc: Option<u8>,
) -> Result<Option<u8>, String> {
    if let Some(ability) = ends_on_save {
        target_saving_throw_state(state, ruleset_catalog, target, ability)?;
        return spell_save_dc_for_resolution(state, ruleset_catalog, override_dc).map(Some);
    }
    let needs_captured_spell_save_dc = ruleset_catalog
        .conditions
        .iter()
        .find(|definition| definition.id == *condition)
        .is_some_and(|definition| {
            definition.movement_trigger.is_some()
                || definition.tags.iter().any(|tag| {
                    matches!(
                        tag,
                        crate::ConditionTag::VerbalSpellSave { .. }
                            | crate::ConditionTag::InspectableDisguise
                    )
                })
        });
    needs_captured_spell_save_dc
        .then(|| spell_save_dc_for_resolution(state, ruleset_catalog, override_dc))
        .transpose()
}

pub(in crate::engine) fn apply_condition_cure_spell_effect(
    state: &mut GameState,
    target: CombatTarget,
    condition: Option<&crate::ContentId>,
    previous: Option<&[CombatCondition]>,
    current: Option<&[CombatCondition]>,
) -> Result<(), String> {
    match (state.combat.as_mut(), previous, current) {
        (None, None, None) if condition.is_none() => Ok(()),
        (Some(combat), Some(previous), Some(current)) => {
            let expected = condition.map_or_else(
                || previous.to_vec(),
                |condition| {
                    project_condition_change(
                        previous,
                        target,
                        condition,
                        None,
                        None,
                        crate::ConditionSaveTiming::EndOfTurn,
                        None,
                        None,
                    )
                },
            );
            if combat.conditions != previous || expected != current {
                return Err("condition cure snapshot does not match combat state".to_owned());
            }
            if let Some(condition) = condition
                && !previous
                    .iter()
                    .any(|active| active.target == target && active.condition == *condition)
            {
                return Err("condition cure did not match an active target condition".to_owned());
            }
            combat.conditions = current.to_vec();
            reconcile_temporary_exhaustion(combat);
            Ok(())
        }
        _ => Err("condition cure snapshot does not match combat state".to_owned()),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "condition snapshots keep duration, save timing, source, and DC validation together"
)]
pub(in crate::engine) fn project_condition_change(
    previous: &[CombatCondition],
    target: CombatTarget,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
    save_timing: crate::ConditionSaveTiming,
    save_dc: Option<u8>,
    source: Option<ConditionSpellSource<'_>>,
) -> Vec<CombatCondition> {
    project_condition_change_with_duration_policy(
        previous,
        target,
        condition,
        rounds,
        ends_on_save,
        save_timing,
        save_dc,
        source,
        false,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "condition snapshots keep duration, save timing, source, and DC validation together"
)]
pub(in crate::engine) fn project_condition_change_with_duration_policy(
    previous: &[CombatCondition],
    target: CombatTarget,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
    save_timing: crate::ConditionSaveTiming,
    save_dc: Option<u8>,
    source: Option<ConditionSpellSource<'_>>,
    replace_existing_duration: bool,
) -> Vec<CombatCondition> {
    let mut projected = previous.to_vec();
    match rounds {
        Some(rounds) => {
            if let Some(active) = projected
                .iter_mut()
                .find(|active| active.target == target && active.condition == *condition)
            {
                active.rounds_remaining = if replace_existing_duration {
                    rounds
                } else {
                    active.rounds_remaining.max(rounds)
                };
                active.ends_on_save = ends_on_save.cloned();
                active.save_timing = save_timing;
                active.save_dc = save_dc;
                active.source_spell = source.map(|source| source.spell.clone());
                active.source_spell_level = source.map(|source| source.level);
                active.concentration_slot_level =
                    source.and_then(|source| source.concentration_slot_level);
                active.sustained_cast = source.and_then(|source| source.sustained_cast);
                active.appearance_description = None;
            } else {
                projected.push(CombatCondition {
                    appearance_description: None,
                    target,
                    condition: condition.clone(),
                    source_spell: source.map(|source| source.spell.clone()),
                    source_spell_level: source.map(|source| source.level),
                    concentration_slot_level: source
                        .and_then(|source| source.concentration_slot_level),
                    rounds_remaining: rounds,
                    ends_on_save: ends_on_save.cloned(),
                    save_timing,
                    save_dc,
                    pending_damage: None,
                    sustained_cast: source.and_then(|source| source.sustained_cast),
                });
            }
        }
        None => {
            projected.retain(|active| active.target != target || active.condition != *condition);
        }
    }
    projected
}
