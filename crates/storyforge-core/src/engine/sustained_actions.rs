//! Resolve sustained actions and condition escape checks.

use super::{
    ChaCha8Rng, CombatAction, CombatCondition, CombatState, CombatTarget, DiceGroup,
    DiceRollRequest, GameEvent, GameState, RulesetCatalog, ability_name,
    active_condition_action_escape, active_sustained_action, append_combat_response,
    apply_exhaustion_d20_penalty, apply_exhaustion_roll_mode, combat_save_roll_mode,
    condition_has_tag, exhaustion_effects_for_target, foresight_combat,
    opponent_strength_or_dexterity_check, roll_attack_with_mode, roll_dice,
    roll_player_strength_check, set_target_hit_points, spell_save_dc, target_saving_throw_state,
};

pub(super) fn resolve_sustained_spell_action(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Result<Vec<GameEvent>, String> {
    let active = active_sustained_action(combat, ruleset)
        .ok_or_else(|| "no active spell grants a sustained action".to_owned())?;
    let cast = active.original_cast(state, ruleset)?;
    let ability = &active.rule.save_ability;
    let (modifier, auto_failed) =
        target_saving_throw_state(state, ruleset, CombatTarget::Enemy, ability)?;
    let mode = combat_save_roll_mode(
        state,
        &combat.conditions,
        ruleset,
        CombatTarget::Enemy,
        ability,
    );
    let (save, save_event) = foresight_combat::roll(
        rng,
        &format!(
            "{}: {} save",
            active.rule.title,
            ability_name(ruleset, ability)
        ),
        modifier,
        mode,
        if auto_failed { None } else { foresight },
    )
    .ok_or_else(|| "the sustained spell save could not be rolled".to_owned())?;
    let success = !auto_failed && save.total >= i16::from(cast.dc);
    let mut dice = vec![active.rule.dice];
    let extra_count = cast.level.saturating_sub(active.spell.level);
    if let Some(sides) = active.rule.extra_die_per_level.filter(|_| extra_count > 0) {
        dice.push(DiceGroup {
            count: extra_count,
            sides,
        });
    }
    let damage_roll = roll_dice(
        rng,
        &DiceRollRequest {
            label: format!("{}: damage", active.rule.title),
            dice,
            modifier: 0,
            mode: crate::RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
    )
    .ok_or_else(|| "the sustained spell damage could not be rolled".to_owned())?;
    let damage = i32::from(damage_roll.total.max(0)) / if success { 2 } else { 1 };
    let amount = damage.min(combat.enemy_hp);
    let remaining_hp = combat.enemy_hp - amount;
    let events = vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::UseSustainedSpell,
        },
        GameEvent::SustainedSpellActionResolved {
            condition: active.condition.condition.clone(),
            save: Box::new(save),
            dc: cast.dc,
            success,
            damage_type: active.rule.damage_type.clone(),
        },
        save_event,
        GameEvent::DiceRolled {
            roll: Box::new(damage_roll),
        },
        GameEvent::CombatDamageApplied {
            target: CombatTarget::Enemy,
            amount,
            remaining_hp,
            concentration_save: None,
            damage_adjustment: None,
        },
    ];
    let mut projected = state.clone();
    set_target_hit_points(&mut projected, CombatTarget::Enemy, remaining_hp)?;
    append_combat_response(events, &projected, ruleset, rng, true)
}

pub(super) fn condition_escape_event(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Option<GameEvent>, String> {
    if let Some(active) = active_sustained_action(combat, ruleset) {
        let dc = active.original_cast(state, ruleset)?.dc;
        return condition_escape_check_event(
            state,
            active.condition,
            active.spell.title.as_str(),
            &active.rule.escape_ability,
            dc,
            combat,
            ruleset,
            rng,
        );
    }
    let Some(active) = active_condition_action_escape(combat, ruleset) else {
        return Ok(None);
    };
    if condition_has_tag(
        ruleset,
        &active.condition.condition,
        crate::ConditionTag::GrappleContest,
    ) {
        let Some((opponent_ability, opponent_modifier)) =
            opponent_strength_or_dexterity_check(&combat.setup, ruleset)
        else {
            return Ok(None);
        };
        let opponent_exhaustion =
            exhaustion_effects_for_target(state, ruleset, CombatTarget::Enemy);
        let opponent_modifier =
            apply_exhaustion_d20_penalty(i16::from(opponent_modifier), opponent_exhaustion)?;
        let opponent_mode =
            apply_exhaustion_roll_mode(crate::RollMode::Normal, opponent_exhaustion, true);
        let opponent_check = roll_attack_with_mode(
            rng,
            &format!(
                "{} grapple escape: {} check",
                combat.setup.enemy_name,
                ability_name(ruleset, opponent_ability)
            ),
            opponent_modifier,
            opponent_mode,
        )
        .ok_or_else(|| "the opponent's grapple escape check could not be rolled".to_owned())?;
        let player_check = roll_player_strength_check(
            state,
            ruleset,
            rng,
            "Grappled escape: Strength (Athletics) check",
            crate::AbilityCheckTag::Grapple,
            None,
        )?;
        return Ok(Some(GameEvent::GrappleEscapeContestResolved {
            condition: active.condition.condition.clone(),
            opponent_ability: opponent_ability.clone(),
            success: opponent_check.total > player_check.total,
            opponent_check: Box::new(opponent_check),
            player_check: Box::new(player_check),
        }));
    }
    let dc = active
        .condition
        .sustained_cast
        .map(|cast| cast.dc)
        .or(active.condition.save_dc)
        .or_else(|| {
            active
                .condition
                .source_spell
                .as_ref()
                .and_then(|_| spell_save_dc(state, ruleset).ok())
        });
    let Some(dc) = dc else {
        return Ok(None);
    };
    condition_escape_check_event(
        state,
        active.condition,
        active.title,
        active.ability,
        dc,
        combat,
        ruleset,
        rng,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "the escape roll must use the active condition and combat snapshot"
)]
pub(super) fn condition_escape_check_event(
    state: &GameState,
    condition: &CombatCondition,
    title: &str,
    ability: &crate::ContentId,
    dc: u8,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Option<GameEvent>, String> {
    let Some(&modifier) = combat.setup.enemy_ability_check_modifiers.get(ability) else {
        return Ok(None);
    };
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Enemy);
    let modifier = apply_exhaustion_d20_penalty(i16::from(modifier), exhaustion)?;
    let mode = apply_exhaustion_roll_mode(crate::RollMode::Normal, exhaustion, true);
    let check = roll_attack_with_mode(
        rng,
        &format!("{title}: {} escape check", ability_name(ruleset, ability)),
        modifier,
        mode,
    )
    .ok_or_else(|| "the condition escape check could not be rolled".to_owned())?;
    let success = check.total >= i16::from(dc);
    Ok(Some(GameEvent::CombatConditionEscapeResolved {
        condition: condition.condition.clone(),
        check: Box::new(check),
        dc,
        success,
    }))
}
