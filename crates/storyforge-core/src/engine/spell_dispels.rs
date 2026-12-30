//! Resolve spell durations and dispel candidates.

use super::{
    BTreeSet, ChaCha8Rng, CombatCondition, CombatTarget, ConditionDuration, ContentId, DiceRoll,
    DispelCandidate, GameState, RulesetCatalog, SpellEffectApplication,
    SpellEffectResolutionContext, casting_check_parameters, condition_has_tag, has_active_feature,
    roll_casting_check, select_dispel_candidate,
};

pub(super) fn conditions_after_spell_dispel(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    spell: &ContentId,
) -> Vec<CombatCondition> {
    conditions
        .iter()
        .filter(|active| {
            active.target != target
                || active.source_spell.as_ref() != Some(spell)
                || condition_has_tag(
                    ruleset,
                    &active.condition,
                    crate::ConditionTag::PersistentForm,
                )
        })
        .cloned()
        .collect()
}

pub(super) fn active_dispel_candidates(
    conditions: &[CombatCondition],
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
) -> Vec<DispelCandidate> {
    let mut candidates = Vec::<DispelCandidate>::new();
    for active in conditions.iter().filter(|active| active.target == target) {
        if condition_has_tag(
            ruleset_catalog,
            &active.condition,
            crate::ConditionTag::PersistentForm,
        ) {
            continue;
        }
        let (Some(source_spell), Some(source_spell_level)) =
            (&active.source_spell, active.source_spell_level)
        else {
            continue;
        };
        let Some(spell) = ruleset_catalog
            .spells
            .iter()
            .find(|spell| spell.id == *source_spell)
        else {
            continue;
        };
        if !(spell.level..=9).contains(&source_spell_level)
            || (excludes_transfiguration && spell.school.eq_ignore_ascii_case("transfiguration"))
            || required_school.is_some_and(|school| !spell.school.eq_ignore_ascii_case(school))
        {
            continue;
        }
        if let Some(candidate) = candidates
            .iter_mut()
            .find(|candidate| candidate.source_spell == *source_spell)
        {
            candidate.source_spell_level = candidate.source_spell_level.max(source_spell_level);
            if active.condition < candidate.condition {
                candidate.condition.clone_from(&active.condition);
            }
        } else {
            candidates.push(DispelCandidate {
                source_spell: source_spell.clone(),
                source_spell_level,
                condition: active.condition.clone(),
            });
        }
    }
    candidates.sort_by(|left, right| left.source_spell.cmp(&right.source_spell));
    candidates
}

pub(super) fn resolve_dispel_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    automatic_spell_level: u8,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
    automatic_success_feature: Option<&crate::ContentId>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "dispel spell requires an active duel".to_owned())?;
    let previous = combat.conditions.clone();
    let candidates = active_dispel_candidates(
        &previous,
        context.ruleset_catalog,
        context.target,
        excludes_transfiguration,
        required_school,
    );
    let (candidate, selection_roll) =
        select_dispel_candidate(&candidates, &previous, context, rng)?;

    let cast_spell_level = context.resolution.effective_spell_level();
    if cast_spell_level < automatic_spell_level {
        return Err("dispel spell was cast below its minimum level".to_owned());
    }
    resolve_dispel_candidate(
        state,
        context,
        candidate,
        selection_roll,
        automatic_success_feature,
        rng,
    )
}

pub(super) fn resolve_dispel_candidate(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    candidate: Option<&DispelCandidate>,
    selection_roll: Option<DiceRoll>,
    automatic_success_feature: Option<&crate::ContentId>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let previous = state
        .combat
        .as_ref()
        .ok_or_else(|| "dispel spell requires an active duel".to_owned())?
        .conditions
        .clone();
    let cast_spell_level = context.resolution.effective_spell_level();
    let Some(candidate) = candidate else {
        return Ok((
            SpellEffectApplication::DispelResolved {
                target: context.target,
                condition: None,
                source_spell: None,
                source_spell_level: None,
                cast_spell_level,
                selection_roll,
                check: None,
                dc: None,
                dispelled: false,
                previous: previous.clone(),
                current: previous,
            },
            None,
        ));
    };
    let automatic_success = candidate.source_spell_level > cast_spell_level
        && has_active_feature(state, automatic_success_feature);
    let check = if candidate.source_spell_level > cast_spell_level && !automatic_success {
        let (modifier, mode) = casting_check_parameters(
            state,
            context.ruleset_catalog,
            context.use_player_casting_features,
        )?;
        Some(roll_casting_check(
            context,
            "dispel check",
            modifier,
            mode,
            rng,
        )?)
    } else {
        None
    };
    let dc = (candidate.source_spell_level > cast_spell_level && !automatic_success)
        .then(|| 10_u8.saturating_add(candidate.source_spell_level));
    let dispelled = dc.is_none_or(|dc| {
        check
            .as_ref()
            .is_some_and(|roll| roll.total >= i16::from(dc))
    });
    let current = if dispelled {
        conditions_after_spell_dispel(
            &previous,
            context.ruleset_catalog,
            context.target,
            &candidate.source_spell,
        )
    } else {
        previous.clone()
    };
    let application = SpellEffectApplication::DispelResolved {
        target: context.target,
        condition: Some(candidate.condition.clone()),
        source_spell: Some(candidate.source_spell.clone()),
        source_spell_level: Some(candidate.source_spell_level),
        cast_spell_level,
        selection_roll,
        check,
        dc,
        dispelled,
        previous,
        current,
    };
    Ok((application, None))
}

pub(super) fn resolve_all_spell_dispels(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let mut projected = state.clone();
    let conditions = &state
        .combat
        .as_ref()
        .ok_or_else(|| "dispel spell requires an active duel".to_owned())?
        .conditions;
    let candidates = active_dispel_candidates(
        conditions,
        context.ruleset_catalog,
        context.target,
        false,
        None,
    );
    let mut attempts = Vec::with_capacity(candidates.len());
    for candidate in &candidates {
        let (application, _) =
            resolve_dispel_candidate(&projected, context, Some(candidate), None, None, rng)?;
        let SpellEffectApplication::DispelResolved { current, .. } = &application else {
            return Err("dispel did not produce a spell result".to_owned());
        };
        projected
            .combat
            .as_mut()
            .ok_or_else(|| "dispel spell requires an active duel".to_owned())?
            .conditions
            .clone_from(current);
        attempts.push(application);
    }
    Ok((
        SpellEffectApplication::AllSpellsDispelled { attempts },
        None,
    ))
}

pub(super) fn resolve_tagged_spell_dispel_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    tag: crate::ConditionTag,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "defensive dispel requires an active duel".to_owned())?;
    let previous = combat.conditions.clone();
    let (removed_spells, current) =
        tagged_spell_dispel_snapshot(&previous, context.ruleset_catalog, context.target, tag);
    Ok((
        SpellEffectApplication::TaggedSpellsDispelled {
            target: context.target,
            tag,
            removed_spells,
            previous,
            current,
        },
        None,
    ))
}

pub(super) fn resolve_combat_area_tag_dispel_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    tag: crate::SpellTag,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let (previous, current) = if let Some(combat) = state.combat.as_ref() {
        let target_position = combat
            .combatant_position_feet(context.target)
            .ok_or_else(|| "the area-dispel target has no encounter position".to_owned())?;
        let previous = combat.areas.clone();
        let current = tagged_combat_area_dispel_snapshot(
            &previous,
            context.ruleset_catalog,
            target_position,
            tag,
        );
        (previous, current)
    } else {
        (Vec::new(), Vec::new())
    };
    Ok((
        SpellEffectApplication::CombatAreasDispelled {
            target: context.target,
            tag,
            previous,
            current,
        },
        None,
    ))
}

pub(super) fn tagged_combat_area_dispel_snapshot(
    areas: &[crate::CombatArea],
    ruleset_catalog: &RulesetCatalog,
    target_position: i32,
    tag: crate::SpellTag,
) -> Vec<crate::CombatArea> {
    areas
        .iter()
        .filter(|area| {
            !area.contains_axis_position(target_position)
                || !ruleset_catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id == area.source_spell)
                    .is_some_and(|spell| spell.tags.contains(&tag))
        })
        .cloned()
        .collect()
}

pub(super) fn tagged_spell_dispel_snapshot(
    conditions: &[CombatCondition],
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    tag: crate::ConditionTag,
) -> (Vec<crate::ContentId>, Vec<CombatCondition>) {
    let mut removed_spells = BTreeSet::new();
    for active in conditions.iter().filter(|active| active.target == target) {
        if condition_has_tag(ruleset_catalog, &active.condition, tag)
            && !condition_has_tag(
                ruleset_catalog,
                &active.condition,
                crate::ConditionTag::PersistentForm,
            )
            && let Some(source_spell) = &active.source_spell
        {
            removed_spells.insert(source_spell.clone());
        }
    }
    let current = conditions
        .iter()
        .filter(|active| {
            condition_has_tag(
                ruleset_catalog,
                &active.condition,
                crate::ConditionTag::PersistentForm,
            ) || active.target != target
                || (!condition_has_tag(ruleset_catalog, &active.condition, tag)
                    && !active
                        .source_spell
                        .as_ref()
                        .is_some_and(|source_spell| removed_spells.contains(source_spell)))
        })
        .cloned()
        .collect();
    (removed_spells.into_iter().collect(), current)
}

pub(super) fn condition_duration_for_target(
    state: &GameState,
    ruleset: &RulesetCatalog,
    condition: &crate::ContentId,
    target: CombatTarget,
    base_rounds: u16,
    overrides: &[crate::SpellConditionDurationOverride],
) -> Result<ConditionDuration, String> {
    // Duel rounds advance after the enemy acts. A condition on the player
    // must survive that boundary to affect the player's next turn.
    let turn_offset = u16::from(
        state.combat.is_some()
            && target == CombatTarget::Player
            && condition_has_tag(
                ruleset,
                condition,
                crate::ConditionTag::DisadvantageOnNextAttack,
            ),
    );
    if overrides.is_empty() {
        return Ok(ConditionDuration {
            rounds: base_rounds.saturating_add(turn_offset),
            replace_existing: false,
        });
    }
    let target_kind = match target {
        CombatTarget::Player => crate::DuelCreatureKind::Living,
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .and_then(|combat| combat.setup.opponent)
            .map(|opponent| opponent.kind)
            .ok_or_else(|| "condition duration needs a defined opponent kind".to_owned())?,
        CombatTarget::AdditionalOpponent(id) => state
            .combat
            .as_ref()
            .and_then(|combat| {
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map(|opponent| opponent.targeting.kind)
            })
            .ok_or_else(|| "condition duration needs a defined opponent kind".to_owned())?,
        CombatTarget::Ally(_) => {
            return Err("condition duration needs a defined ally creature kind".to_owned());
        }
    };
    let override_duration = overrides
        .iter()
        .find(|duration| duration.target_kind == target_kind);
    Ok(ConditionDuration {
        rounds: override_duration
            .map_or(base_rounds, |duration| duration.rounds)
            .saturating_add(turn_offset),
        replace_existing: override_duration.is_some(),
    })
}
