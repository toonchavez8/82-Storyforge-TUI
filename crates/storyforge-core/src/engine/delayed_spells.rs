//! Resolve delayed spell completion.

use super::{
    ChaCha8Rng, CombatAction, CombatState, CombatTarget, GameEvent, GameState, MagicRules,
    RulesetCatalog, SpellCastResolution, SpellCastSource, SpellEffect, SpellEffectApplication,
    TargetedSpellCast, TargetedSpellEffectsContext, active_condition_definitions,
    append_combat_response, apply_spell_effect_application, apply_targeted_spell_effects,
    break_sustaining_effects_on_cast, condition_prevents_actions, consume_free_spell_cast,
    consume_metamagic_resources, duel_cover, magic_rules_for_state, player_has_condition_tag,
    rng_from_state, roll_attack_with_mode, spell_damage_feature_dice, targeted_spell_casting_time,
    validate_condition_cure_selection, validate_forceful_magic_bonus_order,
    validate_free_spell_cast_resource_for_resolution, validate_metamagic_resources,
    validate_targeted_spell_effects,
};

pub(super) fn delayed_action_spell_minimum(
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Option<u8> {
    active_condition_definitions(&combat.conditions, ruleset, target)
        .flat_map(|condition| &condition.tags)
        .filter_map(|tag| match tag {
            crate::ConditionTag::DelayActionSpell { minimum_roll } => Some(*minimum_roll),
            _ => None,
        })
        .min()
}

pub(super) fn delayed_spell_resolution(cast: &TargetedSpellCast) -> Option<&SpellCastResolution> {
    cast.magic_events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    })
}

pub(super) fn validate_delayed_spell_target(
    state: &GameState,
    ruleset: &RulesetCatalog,
    cast: &TargetedSpellCast,
) -> Result<(), String> {
    let resolution = delayed_spell_resolution(cast)
        .ok_or_else(|| "the delayed spell has no cast resolution".to_owned())?;
    let time = targeted_spell_casting_time(
        state,
        ruleset,
        &resolution.spell,
        cast.target,
        resolution.effective_spell_level(),
        resolution.quickened_spell,
        resolution.quickened_spell_action_cantrip_only,
    )?;
    if time != crate::SpellCastingTime::Action {
        return Err("only an action spell can be delayed".to_owned());
    }
    if cast.target == CombatTarget::Enemy
        && cast.area_center_feet_from_player.is_none()
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| duel_cover(combat, cast.target) == crate::Cover::Full)
    {
        return Err("the opponent has full cover from the player".to_owned());
    }
    let base_spell_level = ruleset
        .spells
        .iter()
        .find(|spell| spell.id == resolution.spell)
        .map(|spell| spell.level)
        .ok_or_else(|| "the delayed spell is missing from its ruleset".to_owned())?;
    if state.combat.as_ref().is_some_and(|combat| {
        combat.barrier_blocks_effect_from(CombatTarget::Player, cast.target, Some(base_spell_level))
    }) {
        return Err("the delayed spell target is protected by a spell barrier".to_owned());
    }
    validate_condition_cure_selection(
        state,
        ruleset,
        cast.target,
        resolution,
        cast.condition_to_remove.as_ref(),
    )?;
    validate_targeted_spell_effects(state, ruleset, cast.target, &resolution.effects)
}

pub(super) fn apply_delayed_spell_check(
    state: &mut GameState,
    event: &GameEvent,
    ruleset: &RulesetCatalog,
    magic_rules: &MagicRules,
) -> bool {
    let GameEvent::CombatSpellCastingChecked {
        spell,
        roll,
        delayed,
    } = event
    else {
        return false;
    };
    let Some(combat) = state.combat.as_ref().filter(|combat| {
        combat.outcome.is_none()
            && combat.pending_enemy_attack.is_none()
            && combat.pending_enemy_spell.is_none()
    }) else {
        return false;
    };
    let Some(minimum) = delayed_action_spell_minimum(combat, ruleset, CombatTarget::Player) else {
        return false;
    };
    let mut rng = rng_from_state(state);
    if roll_attack_with_mode(&mut rng, "Spell casting delay", 0, crate::RollMode::Normal).as_ref()
        != Some(roll.as_ref())
        || (roll.total >= i16::from(minimum)) != delayed.is_some()
    {
        return false;
    }
    let mut projected = state.clone();
    if let Some(pending) = delayed {
        let Some(resolution) = delayed_spell_resolution(&pending.cast) else {
            return false;
        };
        if resolution.spell != *spell
            || !pending.cast.applications.is_empty()
            || pending.ready_on_round != combat.round.saturating_add(1)
            || validate_delayed_spell_target(state, ruleset, &pending.cast).is_err()
        {
            return false;
        }
        let Ok(active_rules) = magic_rules_for_state(magic_rules, ruleset, state) else {
            return false;
        };
        break_sustaining_effects_on_cast(&mut projected, ruleset, spell, resolution.slot_level);
        let (Some(original), Some(character)) =
            (state.character.as_ref(), projected.character.as_mut())
        else {
            return false;
        };
        if validate_free_spell_cast_resource_for_resolution(original, ruleset, resolution).is_err()
            || validate_metamagic_resources(original, ruleset, resolution).is_err()
            || active_rules
                .apply_events(
                    &mut character.spellcasting,
                    &pending.cast.magic_events,
                    &ruleset.spells,
                )
                .is_err()
            || consume_free_spell_cast(character, ruleset, resolution).is_err()
            || consume_metamagic_resources(character, resolution).is_err()
        {
            return false;
        }
        if let Some(combat) = projected.combat.as_mut() {
            combat.pending_delayed_spell = Some(pending.clone());
        }
    }
    projected.rng_counter = projected
        .rng_counter
        .saturating_add(u64::try_from(roll.dice.len()).unwrap_or(u64::MAX));
    *state = projected;
    true
}

pub(super) fn apply_delayed_spell_completion(
    state: &mut GameState,
    ruleset: &RulesetCatalog,
    applications: &[SpellEffectApplication],
) -> Result<(), String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "there is no active duel".to_owned())?;
    let pending = combat
        .pending_delayed_spell
        .as_ref()
        .filter(|pending| pending.ready_on_round == combat.round)
        .ok_or_else(|| "there is no delayed spell ready this turn".to_owned())?;
    if combat.outcome.is_some()
        || combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || condition_prevents_actions(combat, CombatTarget::Player, ruleset)
    {
        return Err("the player cannot complete a spell now".to_owned());
    }
    validate_delayed_spell_target(state, ruleset, &pending.cast)?;
    let resolution = delayed_spell_resolution(&pending.cast)
        .ok_or_else(|| "the delayed spell has no cast resolution".to_owned())?;
    let effects = player_spell_effects(state, ruleset, &resolution.effects);
    if effects.len() != applications.len() {
        return Err("the delayed spell effects do not match its plan".to_owned());
    }
    validate_forceful_magic_bonus_order(applications, &spell_damage_feature_dice(state, ruleset))?;
    let mut projected = state.clone();
    for (effect, application) in effects.into_iter().zip(applications) {
        apply_spell_effect_application(
            &mut projected,
            ruleset,
            pending.cast.target,
            effect,
            application,
            false,
            SpellCastSource {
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
            },
        )?;
    }
    if let Some(combat) = projected.combat.as_mut() {
        combat.pending_delayed_spell = None;
    }
    *state = projected;
    Ok(())
}

pub(super) fn resolve_delayed_spell_completion(
    state: &GameState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "there is no active duel".to_owned())?;
    let pending = combat
        .pending_delayed_spell
        .as_ref()
        .filter(|pending| pending.ready_on_round == combat.round)
        .ok_or_else(|| "there is no delayed spell ready this turn".to_owned())?;
    if combat.pending_enemy_attack.is_some()
        || combat.pending_enemy_spell.is_some()
        || condition_prevents_actions(combat, CombatTarget::Player, ruleset)
    {
        return Err("the player cannot complete a spell now".to_owned());
    }
    validate_delayed_spell_target(state, ruleset, &pending.cast)?;
    let resolution = delayed_spell_resolution(&pending.cast)
        .ok_or_else(|| "the delayed spell has no cast resolution".to_owned())?;
    let context = TargetedSpellEffectsContext {
        ruleset_catalog: ruleset,
        magic_rules: None,
        magic_events: &pending.cast.magic_events,
        resolution,
        target: pending.cast.target,
        area_center_feet_from_player: pending.cast.area_center_feet_from_player,
        condition_to_remove: pending.cast.condition_to_remove.as_ref(),
        held_object_target: pending.cast.held_object_target.as_ref(),
        object_drop_direction: pending.cast.object_drop_direction,
        foresight_roll: None,
    };
    let mut candidate_rng = rng.clone();
    let (_, applications, rolls) =
        apply_targeted_spell_effects(state, &context, &mut candidate_rng)?;
    let mut projected = state.clone();
    apply_delayed_spell_completion(&mut projected, ruleset, &applications)?;
    let mut events = vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::CompleteDelayedSpell,
        },
        GameEvent::CombatDelayedSpellCompleted { applications },
    ];
    events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
        roll: Box::new(roll),
    }));
    let events = append_combat_response(events, &projected, ruleset, &mut candidate_rng, true)?;
    *rng = candidate_rng;
    Ok(events)
}

pub(super) fn player_spell_effects<'a>(
    state: &GameState,
    ruleset: &RulesetCatalog,
    effects: &'a [SpellEffect],
) -> Vec<&'a SpellEffect> {
    let limited = state.combat.as_ref().is_some_and(|combat| {
        combat.pending_enemy_attack.is_none()
            && combat.pending_enemy_spell.is_none()
            && player_has_condition_tag(combat, ruleset, crate::ConditionTag::SingleAttackPerTurn)
    });
    let mut attack_seen = false;
    effects
        .iter()
        .filter(|effect| {
            if limited && matches!(effect, SpellEffect::RangedSpellAttack { .. }) {
                let allow = !attack_seen;
                attack_seen = true;
                allow
            } else {
                true
            }
        })
        .collect()
}
