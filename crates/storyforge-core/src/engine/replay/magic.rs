//! Magic event replay.

use super::super::scene_check_bonuses::foresight_scene_bonus_count;

use super::super::{
    AtomicEffect, BTreeSet, CharacterResource, CombatTarget, ContentId, GameEvent, GameState,
    RulesetCatalog, SpellEffectApplication, apply_spell_effect_application,
    completing_hostile_delayed_spell, consume_hostile_spellcasting_penalty,
    derive_current_character, foresight_pool_size, hostile_spell_cast_resolution,
    hostile_spell_cast_source, hostile_spell_was_used_in_current_duel, plan_foresight_refresh,
    player_can_react, validate_hostile_spellcasting_save,
};
use super::rng_from_state;

pub(in crate::engine) fn apply_hostile_spell_cast_event(
    state: &mut GameState,
    cast: &crate::HostileSpellCast,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(), String> {
    if hostile_spell_was_used_in_current_duel(state)
        && !completing_hostile_delayed_spell(state, &cast.action)
    {
        return Err("hostile spell event does not match the available encounter action".to_owned());
    }
    let casting_save_success = validate_hostile_spellcasting_save(
        state,
        &cast.action,
        cast.casting_save.as_ref(),
        ruleset_catalog,
    )?;
    if casting_save_success == Some(false) {
        if !cast.applications.is_empty() {
            return Err("a failed verbal-spell save must waste the hostile spell".to_owned());
        }
        if cast.condition_resistance.is_some() {
            return Err(
                "a spell that failed its casting save cannot offer condition resistance".to_owned(),
            );
        }
        let mut projected = state.clone();
        consume_hostile_spellcasting_penalty(&mut projected, cast.casting_save.as_ref());
        clear_matching_pending_hostile_spell(&mut projected, &cast.action);
        *state = projected;
        return Ok(());
    }
    let resolution = hostile_spell_cast_resolution(state, &cast.action, ruleset_catalog)?;
    if resolution.effects.len() != cast.applications.len() {
        return Err("hostile spell event does not match a supported effect plan".to_owned());
    }
    let expected_resistance = condition_resistance_for_cast(
        state,
        ruleset_catalog,
        &cast.action.spell,
        &cast.applications,
    );
    if cast.condition_resistance != expected_resistance {
        return Err(
            "hostile spell condition-resistance choices do not match the applied conditions"
                .to_owned(),
        );
    }
    let source = hostile_spell_cast_source(&resolution, &cast.action, None);
    let mut projected = state.clone();
    consume_hostile_spellcasting_penalty(&mut projected, cast.casting_save.as_ref());
    for (effect, application) in resolution.effects.iter().zip(&cast.applications) {
        apply_spell_effect_application(
            &mut projected,
            ruleset_catalog,
            CombatTarget::Player,
            effect,
            application,
            false,
            source,
        )?;
    }
    clear_matching_pending_hostile_spell(&mut projected, &cast.action);
    if let Some(combat) = projected.combat.as_mut() {
        combat
            .pending_condition_resistance
            .clone_from(&cast.condition_resistance);
    }
    if cast.condition_resistance.is_some() {
        projected.advance_combat_reaction_sequence();
    }
    *state = projected;
    Ok(())
}

pub(in crate::engine) fn condition_resistance_for_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    source_spell: &ContentId,
    applications: &[SpellEffectApplication],
) -> Option<crate::PendingConditionResistance> {
    let resource = available_condition_resistance_resource(state, ruleset_catalog)?;
    let mut conditions = BTreeSet::new();
    for application in applications {
        collect_spell_condition_resistance_candidates(application, source_spell, &mut conditions);
    }
    (!conditions.is_empty()).then(|| crate::PendingConditionResistance {
        source_spell: source_spell.clone(),
        resource,
        conditions: conditions.into_iter().collect(),
    })
}

pub(in crate::engine) fn available_condition_resistance_resource(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Option<ContentId> {
    let combat = state.combat.as_ref()?;
    if combat.outcome.is_some() || !player_can_react(combat, ruleset_catalog) {
        return None;
    }
    let character = state.character.as_ref()?;
    character.features.iter().find_map(|feature_id| {
        let feature = ruleset_catalog
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)?;
        feature.effects.iter().find_map(|effect| {
            let AtomicEffect::ResistOneConditionOncePerLongRest { resource } = effect else {
                return None;
            };
            let previous = derive_current_character(state, ruleset_catalog)
                .ok()??
                .resources
                .get(resource)
                .copied()?;
            (previous.current > 0 && previous.current <= previous.maximum).then(|| resource.clone())
        })
    })
}

pub(in crate::engine) fn collect_spell_condition_resistance_candidates(
    application: &SpellEffectApplication,
    source_spell: &ContentId,
    conditions: &mut BTreeSet<ContentId>,
) {
    match application {
        SpellEffectApplication::ConditionsChanged {
            target: CombatTarget::Player,
            condition,
            source_spell: Some(applied_spell),
            previous,
            current,
            ..
        } if applied_spell == source_spell
            && previous != current
            && current.iter().any(|active| {
                active.target == CombatTarget::Player
                    && active.condition == *condition
                    && active.source_spell.as_ref() == Some(source_spell)
            }) =>
        {
            conditions.insert(condition.clone());
        }
        SpellEffectApplication::RangedSpellAttack { on_hit, .. }
        | SpellEffectApplication::SavingThrow {
            effects: on_hit, ..
        }
        | SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            effects: on_hit, ..
        } => {
            for nested in on_hit {
                collect_spell_condition_resistance_candidates(nested, source_spell, conditions);
            }
        }
        SpellEffectApplication::HostileSpellInterruption {
            condition_application: Some(nested),
            ..
        } => collect_spell_condition_resistance_candidates(nested, source_spell, conditions),
        SpellEffectApplication::HitPointBudgetArea { targets, .. } => {
            for target in targets {
                if let Some(nested) = &target.condition_application {
                    collect_spell_condition_resistance_candidates(nested, source_spell, conditions);
                }
            }
        }
        SpellEffectApplication::Area { targets, .. } => {
            for target in targets {
                for nested in &target.effects {
                    collect_spell_condition_resistance_candidates(nested, source_spell, conditions);
                }
            }
        }
        _ => {}
    }
}

pub(in crate::engine) fn apply_combat_condition_resisted_event(
    state: &mut GameState,
    event: &GameEvent,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(), String> {
    let GameEvent::CombatConditionResisted {
        source_spell,
        condition,
        resource,
        previous_resource,
        current_resource,
        previous_conditions,
        current_conditions,
    } = event
    else {
        return Err("expected a condition-resistance event".to_owned());
    };
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "condition resistance requires an active duel".to_owned())?;
    let pending = combat
        .pending_condition_resistance
        .as_ref()
        .ok_or_else(|| "there is no pending condition to resist".to_owned())?;
    if pending.source_spell != *source_spell
        || pending.resource != *resource
        || !pending.conditions.contains(condition)
        || combat.player_reaction_used
        || combat.conditions != *previous_conditions
    {
        return Err(
            "condition-resistance selection does not match the pending reaction".to_owned(),
        );
    }
    if !combat.conditions.iter().any(|active| {
        active.target == CombatTarget::Player
            && active.condition == *condition
            && active.source_spell.as_ref() == Some(source_spell)
    }) {
        return Err("the selected spell condition is no longer active".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "condition resistance requires an installed character".to_owned())?;
    if !character.features.iter().any(|feature_id| {
        ruleset_catalog
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)
            .is_some_and(|feature| {
                feature.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        AtomicEffect::ResistOneConditionOncePerLongRest {
                            resource: feature_resource
                        } if feature_resource == resource
                    )
                })
            })
    }) {
        return Err("the character has no feature that grants this resistance".to_owned());
    }
    let previous = derive_current_character(state, ruleset_catalog)
        .map_err(|reason| format!("condition resistance cannot derive resources: {reason}"))?
        .and_then(|derived| derived.resources.get(resource).copied())
        .ok_or_else(|| "the condition-resistance resource is unavailable".to_owned())?;
    let expected_resource = CharacterResource {
        current: previous
            .current
            .checked_sub(1)
            .ok_or_else(|| "no condition-resistance uses remain".to_owned())?,
        maximum: previous.maximum,
    };
    if previous != *previous_resource || expected_resource != *current_resource {
        return Err("condition-resistance resource snapshots do not match".to_owned());
    }
    let mut expected_conditions = combat.conditions.clone();
    expected_conditions.retain(|active| {
        active.target != CombatTarget::Player
            || active.condition != *condition
            || active.source_spell.as_ref() != Some(source_spell)
    });
    if expected_conditions != *current_conditions {
        return Err("condition-resistance condition snapshots do not match".to_owned());
    }
    let mut projected = state.clone();
    let projected_character = projected
        .character
        .as_mut()
        .ok_or_else(|| "condition resistance requires an installed character".to_owned())?;
    projected_character
        .resources
        .insert(resource.clone(), *current_resource);
    let projected_combat = projected
        .combat
        .as_mut()
        .ok_or_else(|| "condition resistance requires an active duel".to_owned())?;
    projected_combat.conditions.clone_from(current_conditions);
    projected_combat.pending_condition_resistance = None;
    projected_combat.player_reaction_used = true;
    *state = projected;
    Ok(())
}

pub(in crate::engine) fn clear_matching_pending_hostile_spell(
    state: &mut GameState,
    action: &crate::DuelHostileSpellAction,
) {
    if let Some(combat) = state.combat.as_mut() {
        if combat
            .pending_enemy_spell
            .as_deref()
            .is_some_and(|pending| pending.action == *action)
        {
            combat.pending_enemy_spell = None;
        }
        if combat
            .pending_hostile_delayed_spell
            .as_ref()
            .is_some_and(|pending| {
                pending.ready_on_round == combat.round && pending.action == *action
            })
        {
            combat.pending_hostile_delayed_spell = None;
        }
    }
}

pub(in crate::engine) fn apply_foresight_event(
    state: &mut GameState,
    events: &[GameEvent],
    event_index: usize,
    ruleset_catalog: &RulesetCatalog,
) {
    let Some(event) = events.get(event_index) else {
        return;
    };
    match event {
        GameEvent::ForesightRefreshed { rolls } => {
            let prior = &events[..event_index];
            if prior
                .iter()
                .any(|entry| matches!(entry, GameEvent::Rested { .. }))
                && !prior
                    .iter()
                    .any(|entry| matches!(entry, GameEvent::ForesightRefreshed { .. }))
                && plan_foresight_refresh(state, ruleset_catalog, &mut rng_from_state(state))
                    .as_ref()
                    == Some(event)
            {
                state.foresight_rolls.clone_from(rolls);
                state.rng_counter = state
                    .rng_counter
                    .saturating_add(u64::try_from(rolls.len()).unwrap_or(u64::MAX));
            }
        }
        GameEvent::ForesightRollUsed { index, value } => {
            let check_index = if matches!(events.get(event_index + 1),
                Some(GameEvent::DiceRolled { roll }) if roll.request.label == "Stealth detection")
            {
                event_index + 2
            } else {
                event_index + 1
            };
            let bonus_count = match events.get(check_index) {
                Some(GameEvent::AbilityCheckRolled {
                    ability,
                    roll,
                    dice: Some(dice),
                    ..
                }) if roll == value => {
                    foresight_scene_bonus_count(state, ruleset_catalog, *ability, dice, *value)
                }
                _ => None,
            };
            if foresight_pool_size(state, ruleset_catalog).is_some()
                && let Some(bonus_count) = bonus_count
                && events[..event_index]
                    .iter()
                    .any(|entry| matches!(entry, GameEvent::SceneChoiceResolved { .. }))
                && state.foresight_rolls.get(*index) == Some(value)
            {
                state.foresight_rolls.remove(*index);
                state.rng_counter = state.rng_counter.saturating_add(bonus_count);
            }
        }
        _ => {}
    }
}
