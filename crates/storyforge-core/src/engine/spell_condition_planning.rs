//! Plan spell conditions, cures, and hostile interruptions.

use super::{
    ChaCha8Rng, CombatState, CombatTarget, ConditionSpellSource, ContentId, DiceRoll, GameState,
    SpellEffectApplication, SpellEffectResolutionContext, attach_pending_damage,
    capture_sustained_cast, casting_check_parameters, clear_player_harmed_conditions,
    concentration_slot_level_override, condition_application_is_immune,
    condition_can_live_in_world, condition_has_tag, condition_is_inside_dousing_area,
    condition_spell_save_dc, is_concentration_spell, is_dedicated_spell, project_condition_change,
    project_condition_change_with_duration_policy, roll_casting_check,
    stabilization_only_condition,
};

#[expect(
    clippy::too_many_arguments,
    reason = "condition application validates its save timing and captured spell source together"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the resolver computes condition timing, source provenance, and its replayable snapshot together"
)]
pub(super) fn resolve_condition_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    condition: &crate::ContentId,
    rounds: Option<u16>,
    ends_on_save: Option<&crate::ContentId>,
    save_timing: crate::ConditionSaveTiming,
    damage_at_target_turn_end: Option<&crate::SpellDelayedDamage>,
    half_damage: bool,
    replace_existing_duration: bool,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let Some(combat) = state.combat.as_ref() else {
        let has_valid_world_change = state.world.is_some()
            && context.target == CombatTarget::Player
            && rounds.is_none_or(|rounds| rounds > 0)
            && ends_on_save.is_none()
            && damage_at_target_turn_end.is_none()
            && !half_damage
            && condition_can_live_in_world(context.ruleset_catalog, condition);
        if has_valid_world_change {
            if rounds.is_some()
                && (is_concentration_spell(
                    context.ruleset_catalog,
                    &context.resolution.spell,
                    context.resolution.slot_level,
                ) || is_dedicated_spell(context.ruleset_catalog, &context.resolution.spell))
            {
                return Err(
                    "concentration and dedicated conditions require an active duel".to_owned(),
                );
            }
            let previous = state
                .world
                .as_ref()
                .map_or_else(Vec::new, |world| world.timed_conditions.clone());
            let source = rounds.map(|_| ConditionSpellSource {
                spell: &context.resolution.spell,
                level: context.resolution.resistant_spell_level(),
                concentration_slot_level: None,
                sustained_cast: None,
            });
            let save_dc = if rounds.is_some() {
                condition_spell_save_dc(
                    state,
                    context.ruleset_catalog,
                    context.target,
                    condition,
                    None,
                    context.save_dc_override,
                )?
            } else {
                None
            };
            let current = if rounds.is_some_and(|duration| duration > 0)
                && condition_application_is_immune(
                    context.ruleset_catalog,
                    &previous,
                    context.target,
                    condition,
                ) {
                previous.clone()
            } else {
                project_condition_change_with_duration_policy(
                    &previous,
                    context.target,
                    condition,
                    rounds,
                    None,
                    save_timing,
                    save_dc,
                    source,
                    replace_existing_duration,
                )
            };
            return Ok((
                SpellEffectApplication::WorldConditionsChanged {
                    target: context.target,
                    condition: condition.clone(),
                    source_spell: source.map(|source| source.spell.clone()),
                    source_spell_level: source.map(|source| source.level),
                    previous,
                    current,
                },
                None,
            ));
        }
        if rounds.is_some_and(|rounds| rounds > 0)
            && ends_on_save.is_none()
            && damage_at_target_turn_end.is_none()
            && !half_damage
            && stabilization_only_condition(context.ruleset_catalog, condition)
        {
            return Ok((
                SpellEffectApplication::ConditionNotTrackedOutsideDuel {
                    target: context.target,
                    condition: condition.clone(),
                },
                None,
            ));
        }
        return Err("condition effects require an active duel".to_owned());
    };
    let previous = combat.conditions.clone();
    let save_dc = condition_spell_save_dc(
        state,
        context.ruleset_catalog,
        context.target,
        condition,
        ends_on_save,
        context.save_dc_override,
    )?;
    // Falling changes the target's posture. Ending the spell does not stand
    // the creature back up.
    let (source_spell, source_spell_level) = if rounds.is_some()
        && !condition_has_tag(
            context.ruleset_catalog,
            condition,
            crate::ConditionTag::Prone,
        ) {
        (
            Some(context.resolution.spell.clone()),
            Some(context.resolution.resistant_spell_level()),
        )
    } else {
        (None, None)
    };
    let sustained_cast = capture_sustained_cast(
        state,
        context.ruleset_catalog,
        condition,
        &context.resolution.spell,
        rounds.map(|_| context.resolution.effective_spell_level()),
    )?;
    let doused_by_active_area = condition_is_inside_dousing_area(
        combat,
        context.ruleset_catalog,
        context.target,
        condition,
    );
    let mut current = if doused_by_active_area {
        let mut current = previous.clone();
        current.retain(|active| {
            active.target != context.target
                || !condition_has_tag(
                    context.ruleset_catalog,
                    &active.condition,
                    crate::ConditionTag::ExposedFlame,
                )
        });
        current
    } else if rounds.is_some_and(|duration| duration > 0)
        && condition_application_is_immune(
            context.ruleset_catalog,
            &previous,
            context.target,
            condition,
        )
    {
        previous.clone()
    } else {
        project_condition_change_with_duration_policy(
            &previous,
            context.target,
            condition,
            rounds,
            ends_on_save,
            save_timing,
            save_dc,
            source_spell
                .as_ref()
                .zip(source_spell_level)
                .map(|(spell, level)| ConditionSpellSource {
                    spell,
                    level,
                    concentration_slot_level: concentration_slot_level_override(
                        context.ruleset_catalog,
                        spell,
                        level,
                        context.resolution.slot_level,
                    ),
                    sustained_cast,
                }),
            replace_existing_duration,
        )
    };
    attach_pending_damage(
        &mut current,
        context.target,
        condition,
        damage_at_target_turn_end,
        half_damage,
    );
    if matches!(
        context.target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) && rounds.is_some()
        && context.use_player_casting_features
        && let Some(combat) = state.combat.as_ref()
    {
        clear_player_harmed_conditions(
            &mut current,
            context.ruleset_catalog,
            &combat.setup,
            context.target,
            Some(condition),
        );
    }
    Ok((
        SpellEffectApplication::ConditionsChanged {
            target: context.target,
            condition: condition.clone(),
            source_spell,
            source_spell_level,
            previous,
            current,
            temporary_exhaustion: None,
        },
        None,
    ))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the typed condition resolver receives the source effect fields together"
)]
pub(super) fn resolve_temporary_exhaustion_condition(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    condition: &crate::ContentId,
    rounds: u16,
    ends_on_save: &crate::ContentId,
    save_timing: crate::ConditionSaveTiming,
    base_levels: u8,
    upcast: &[crate::TemporaryExhaustionUpcast],
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy {
        return Err("temporary exhaustion currently requires the duel opponent".to_owned());
    }
    let imposed_levels = temporary_exhaustion_levels(
        base_levels,
        upcast,
        context.resolution.effective_spell_level(),
    );
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "temporary exhaustion requires an active duel".to_owned())?;
    let temporary_exhaustion =
        expected_temporary_exhaustion_state(combat, condition, imposed_levels)?;
    let (mut application, roll) = resolve_condition_spell_effect(
        state,
        context,
        condition,
        Some(rounds),
        Some(ends_on_save),
        save_timing,
        None,
        false,
        false,
    )?;
    let SpellEffectApplication::ConditionsChanged {
        temporary_exhaustion: recorded,
        ..
    } = &mut application
    else {
        return Err("temporary exhaustion did not produce a condition change".to_owned());
    };
    *recorded = Some(temporary_exhaustion);
    Ok((application, roll))
}

pub(super) fn temporary_exhaustion_levels(
    base_levels: u8,
    upcast: &[crate::TemporaryExhaustionUpcast],
    slot_level: u8,
) -> u8 {
    upcast
        .iter()
        .rfind(|step| step.slot_level <= slot_level)
        .map_or(base_levels, |step| step.levels)
}

pub(super) fn expected_temporary_exhaustion_state(
    combat: &CombatState,
    condition: &crate::ContentId,
    requested_levels: u8,
) -> Result<crate::TemporaryExhaustionState, String> {
    if !(1..=5).contains(&requested_levels) {
        return Err("temporary exhaustion level is outside the supported range".to_owned());
    }
    let previous = combat.temporary_exhaustion.as_ref();
    if previous.is_some_and(|active| active.condition != *condition) {
        return Err("another temporary exhaustion effect is already active".to_owned());
    }
    Ok(crate::TemporaryExhaustionState {
        condition: condition.clone(),
        baseline_levels: previous.map_or(combat.enemy_exhaustion_levels, |active| {
            active.baseline_levels
        }),
        imposed_levels: previous.map_or(requested_levels, |active| {
            active.imposed_levels.max(requested_levels)
        }),
    })
}

pub(super) fn resolve_hostile_spell_interruption(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    ability_check_dc_base: u8,
    condition: &ContentId,
    rounds: u16,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if context.target != CombatTarget::Enemy {
        return Err("a hostile spell reaction must target its opponent".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "a hostile spell reaction requires an active duel".to_owned())?;
    let pending = combat
        .pending_enemy_spell
        .as_deref()
        .ok_or_else(|| "there is no pending opponent spell to interrupt".to_owned())?;
    if combat.setup.enemy_spell_action.as_deref() != Some(&pending.action)
        || !pending.action.has_valid_setup()
        || pending
            .casting_save
            .as_ref()
            .is_some_and(|save| !save.success)
    {
        return Err("the pending opponent spell cannot be interrupted".to_owned());
    }
    let incoming_spell = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == pending.action.spell)
        .ok_or_else(|| "the pending opponent spell is missing from the ruleset".to_owned())?;
    let counter_slot_level = context
        .resolution
        .slot_level
        .ok_or_else(|| "the hostile spell reaction requires a leveled spell slot".to_owned())?;
    let incoming_verbal = incoming_spell.casting.verbal_component;
    let mut check_roll = None;
    let mut check_dc = None;
    let interrupted = if !incoming_verbal {
        false
    } else if pending.action.cast_level <= counter_slot_level {
        true
    } else {
        let dc = ability_check_dc_base
            .checked_add(pending.action.cast_level)
            .ok_or_else(|| "the hostile spell interruption DC is out of range".to_owned())?;
        let (modifier, mode) = casting_check_parameters(
            state,
            context.ruleset_catalog,
            context.use_player_casting_features,
        )?;
        let roll = roll_casting_check(context, "interruption check", modifier, mode, rng)?;
        let success = roll.total >= i16::from(dc);
        check_roll = Some(Box::new(roll));
        check_dc = Some(dc);
        success
    };
    let condition_application = if interrupted || !incoming_verbal {
        let rounds = rounds
            .checked_add(1)
            .ok_or_else(|| "the hostile spell condition duration is out of range".to_owned())?;
        let (application, roll) = resolve_condition_spell_effect(
            state,
            context,
            condition,
            Some(rounds),
            None,
            crate::ConditionSaveTiming::EndOfTurn,
            None,
            false,
            false,
        )?;
        if roll.is_some() {
            return Err("Langlock's condition must not roll during application".to_owned());
        }
        Some(Box::new(application))
    } else {
        None
    };
    Ok((
        SpellEffectApplication::HostileSpellInterruption {
            target: context.target,
            incoming_action: Box::new(pending.action.clone()),
            check_roll,
            check_dc,
            check_uses_conditions: true,
            interrupted,
            condition_application,
        },
        None,
    ))
}

pub(super) fn resolve_condition_cure_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    allowed_conditions: &[crate::ContentId],
    must_meet_source_spell_level: bool,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let previous = state
        .combat
        .as_ref()
        .map(|combat| combat.conditions.clone());
    let selected = context.condition_to_remove.cloned();
    if let Some(condition) = selected.as_ref() {
        if !allowed_conditions.contains(condition) {
            return Err("the selected condition is not available to this spell".to_owned());
        }
        if !previous.as_ref().is_some_and(|conditions| {
            conditions
                .iter()
                .any(|active| active.target == context.target && active.condition == *condition)
        }) {
            return Err("the selected condition is not active on the chosen target".to_owned());
        }
        if must_meet_source_spell_level
            && !context.resolution.can_cure_condition(
                context.target,
                condition,
                previous.as_deref().unwrap_or_default(),
            )
        {
            return Err("the condition's source spell level exceeds this cure's level".to_owned());
        }
    }
    let current = previous.as_ref().map(|conditions| {
        selected.as_ref().map_or_else(
            || conditions.clone(),
            |condition| {
                project_condition_change(
                    conditions,
                    context.target,
                    condition,
                    None,
                    None,
                    crate::ConditionSaveTiming::EndOfTurn,
                    None,
                    None,
                )
            },
        )
    });
    Ok((
        SpellEffectApplication::ConditionCureResolved {
            target: context.target,
            condition: selected,
            previous,
            current,
        },
        None,
    ))
}
