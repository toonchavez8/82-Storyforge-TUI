//! Apply and validate hostile spell interruptions.

use super::super::{
    CombatTarget, ContentId, DiceGroup, GameEvent, GameState, RulesetCatalog, SpellCastSource,
    SpellEffect, SpellEffectApplication, apply_spell_effect_application,
    spell_cast_resolution_from_magic_events, spellcasting_ability_modifier, validate_casting_check,
    validate_effect_roll,
};

pub(in crate::engine) fn apply_hostile_spell_interruption_application(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    apply_hostile_spell_interruption_application_with_condition_timing(
        state,
        ruleset_catalog,
        target,
        effect,
        application,
        cast_source,
        false,
    )
}

pub(in crate::engine) fn apply_hostile_spell_interruption_application_with_condition_timing(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    cast_source: SpellCastSource<'_>,
    defer_condition_application: bool,
) -> Result<(), String> {
    let incoming_verbal = validate_hostile_spell_interruption_application(
        state,
        ruleset_catalog,
        target,
        effect,
        application,
        cast_source,
    )?;
    let SpellEffect::InterruptHostileSpell {
        condition, rounds, ..
    } = effect
    else {
        return Err("hostile spell interruption snapshot has a different effect".to_owned());
    };
    let SpellEffectApplication::HostileSpellInterruption {
        interrupted,
        condition_application,
        ..
    } = application
    else {
        return Err("hostile spell interruption snapshot has a different application".to_owned());
    };
    let applies_condition = *interrupted || !incoming_verbal;
    if defer_condition_application && (!applies_condition || *interrupted || incoming_verbal) {
        return Err("only an uninterruptible nonverbal spell condition can be deferred".to_owned());
    }
    if applies_condition {
        let condition_application = condition_application
            .as_deref()
            .ok_or_else(|| "the Langlock condition application is missing".to_owned())?;
        if !defer_condition_application {
            apply_langlock_condition_application(
                state,
                ruleset_catalog,
                target,
                condition,
                *rounds,
                condition_application,
                cast_source,
            )?;
        }
    } else if condition_application.is_some() {
        return Err("the Langlock condition is not due after this check".to_owned());
    }
    if *interrupted {
        let combat = state
            .combat
            .as_mut()
            .ok_or_else(|| "hostile spell interruption lost its duel".to_owned())?;
        combat.pending_enemy_spell = None;
        combat.pending_hostile_delayed_spell = None;
    }
    Ok(())
}

pub(in crate::engine) fn apply_langlock_condition_application(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    condition: &ContentId,
    rounds: u16,
    condition_application: &SpellEffectApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<(), String> {
    let rounds = rounds
        .checked_add(1)
        .ok_or_else(|| "the Langlock condition duration is out of range".to_owned())?;
    let condition_effect = SpellEffect::ApplyCondition {
        condition: condition.clone(),
        rounds,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        damage_at_target_turn_end: None,
        target_duration_overrides: Vec::new(),
    };
    apply_spell_effect_application(
        state,
        ruleset_catalog,
        target,
        &condition_effect,
        condition_application,
        false,
        cast_source,
    )
}

pub(in crate::engine) fn should_defer_nonverbal_hostile_spell_condition(
    events: &[GameEvent],
    event_index: usize,
    ruleset_catalog: &RulesetCatalog,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
) -> bool {
    let (
        SpellEffect::InterruptHostileSpell { .. },
        SpellEffectApplication::HostileSpellInterruption {
            incoming_action,
            interrupted: false,
            condition_application: Some(_),
            ..
        },
    ) = (effect, application)
    else {
        return false;
    };
    let is_nonverbal = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == incoming_action.spell)
        .is_some_and(|spell| !spell.casting.verbal_component);
    is_nonverbal
        && events
            .get(event_index.saturating_add(1)..)
            .is_some_and(|remaining| {
                remaining.iter().any(|event| {
                    matches!(event,
                        GameEvent::CombatHostileSpellCast(cast)
                            if cast.action == **incoming_action
                    )
                })
            })
}

pub(in crate::engine) fn apply_deferred_nonverbal_hostile_spell_condition(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
    event_index: usize,
    hostile_cast: &crate::HostileSpellCast,
) -> Result<(), String> {
    let Some(spell) = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == hostile_cast.action.spell)
    else {
        return Ok(());
    };
    if spell.casting.verbal_component {
        return Ok(());
    }

    let deferred_application = events[..event_index].iter().rev().find_map(|event| {
        let GameEvent::TargetedSpellCast(reaction_cast) = event else {
            return None;
        };
        if reaction_cast.target != CombatTarget::Enemy {
            return None;
        }
        let resolution = spell_cast_resolution_from_magic_events(&reaction_cast.magic_events)?;
        resolution
            .effects
            .iter()
            .zip(&reaction_cast.applications)
            .find_map(|(effect, application)| match (effect, application) {
                (
                    SpellEffect::InterruptHostileSpell {
                        condition, rounds, ..
                    },
                    SpellEffectApplication::HostileSpellInterruption {
                        incoming_action,
                        interrupted: false,
                        condition_application: Some(condition_application),
                        ..
                    },
                ) if incoming_action.as_ref() == &hostile_cast.action => Some((
                    resolution,
                    condition,
                    *rounds,
                    condition_application.as_ref(),
                )),
                _ => None,
            })
    });
    let Some((resolution, condition, rounds, condition_application)) = deferred_application else {
        return Ok(());
    };
    let cast_source = SpellCastSource {
        spell: &resolution.spell,
        caster: CombatTarget::Player,
        level: resolution.effective_spell_level(),
        slot_level: resolution.slot_level,
        resistant_level: resolution.resistant_spell_level(),
        save_dc_override: None,
        spell_attack_bonus_override: None,
        casting_ability_modifier_override: None,
        automatic_success_target: None,
        use_player_casting_features: true,
        foresight_roll_used: false,
    };
    apply_langlock_condition_application(
        state,
        ruleset_catalog,
        CombatTarget::Enemy,
        condition,
        rounds,
        condition_application,
        cast_source,
    )
}

pub(in crate::engine) fn validate_hostile_spell_interruption_application(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    effect: &SpellEffect,
    application: &SpellEffectApplication,
    cast_source: SpellCastSource<'_>,
) -> Result<bool, String> {
    let SpellEffect::InterruptHostileSpell {
        ability_check_dc_base,
        ..
    } = effect
    else {
        return Err("hostile spell interruption snapshot has a different effect".to_owned());
    };
    let SpellEffectApplication::HostileSpellInterruption {
        target: application_target,
        incoming_action,
        check_roll,
        check_dc,
        check_uses_conditions,
        interrupted,
        ..
    } = application
    else {
        return Err("hostile spell interruption snapshot has a different application".to_owned());
    };
    if *application_target != target {
        return Err("hostile spell interruption target does not match".to_owned());
    }
    if target != CombatTarget::Enemy || cast_source.slot_level.is_none() {
        return Err("hostile spell interruption has an invalid target or slot".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "hostile spell interruption requires an active duel".to_owned())?;
    let pending = combat
        .pending_enemy_spell
        .as_deref()
        .ok_or_else(|| "there is no pending opponent spell to interrupt".to_owned())?;
    if combat.setup.enemy_spell_action.as_deref() != Some(&pending.action)
        || pending.action != **incoming_action
        || pending
            .casting_save
            .as_ref()
            .is_some_and(|save| !save.success)
    {
        return Err("hostile spell interruption does not match the pending cast".to_owned());
    }
    let reaction_spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == *cast_source.spell)
        .ok_or_else(|| "hostile spell reaction is missing from the ruleset".to_owned())?;
    if reaction_spell.casting.reaction_trigger
        != Some(crate::SpellReactionTrigger::WhenOpponentCastsSpell)
    {
        return Err("the selected spell is not a hostile spell reaction".to_owned());
    }
    let incoming_spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == pending.action.spell)
        .ok_or_else(|| "the pending opponent spell is missing from the ruleset".to_owned())?;
    let incoming_verbal = incoming_spell.casting.verbal_component;
    let slot_level = cast_source.slot_level.unwrap_or_default();
    let (expected_check_dc, expected_interrupted) = if !incoming_verbal {
        (None, false)
    } else if pending.action.cast_level <= slot_level {
        (None, true)
    } else {
        let dc = ability_check_dc_base
            .checked_add(pending.action.cast_level)
            .ok_or_else(|| "hostile spell interruption DC is out of range".to_owned())?;
        let roll = check_roll
            .as_deref()
            .ok_or_else(|| "hostile spell interruption check is missing".to_owned())?;
        if *check_uses_conditions {
            validate_casting_check(state, ruleset_catalog, cast_source.into(), roll)?;
        } else {
            // Older saves recorded interruption checks without condition modifiers.
            let modifier = spellcasting_ability_modifier(state, ruleset_catalog)?;
            validate_effect_roll(
                roll,
                &[DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier,
            )?;
        }
        (Some(dc), roll.total >= i16::from(dc))
    };
    if expected_check_dc != *check_dc || expected_interrupted != *interrupted {
        return Err("hostile spell interruption check does not match its cast facts".to_owned());
    }
    if incoming_verbal && pending.action.cast_level > slot_level && check_roll.is_none() {
        return Err("a higher-level verbal spell requires an ability check".to_owned());
    }
    if (!incoming_verbal || pending.action.cast_level <= slot_level) && check_roll.is_some() {
        return Err("this hostile spell interruption must not roll an ability check".to_owned());
    }
    Ok(incoming_verbal)
}
