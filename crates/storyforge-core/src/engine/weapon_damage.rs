//! Calculate and validate unarmed and weapon attack damage.

use super::{
    Ability, CombatAction, CombatTarget, GameEvent, GameState, RulesetCatalog, ability_modifier,
    apply_exhaustion_d20_penalty, condition_prevents_actions, configured_ability_modifier,
    derive_current_character, duel_armor_class, exhaustion_effects_for_target, proficiency_bonus,
    replayed_unarmed_strike_damage, target_hit_points, unarmed_strike_attack_mode_at_target,
    unarmed_strike_attack_roll_is_valid, within_melee_duel_range_at_target,
};

pub(super) fn unarmed_strike_damage_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
    damage_event_index: usize,
    adjustment: &crate::CombatDamageAdjustment,
    target: CombatTarget,
) -> bool {
    if !matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::UnarmedStrike | CombatAction::MartialTakedown
        })
    ) {
        return false;
    }
    if matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::MartialTakedown
        })
    ) && !events[..damage_event_index].iter().any(|event| {
        matches!(
            event,
            GameEvent::CombatGrappleResolved { success: true, .. }
        )
    }) {
        return false;
    }
    let Some(combat) = state.combat.as_ref().filter(|combat| {
        combat.outcome.is_none()
            && target_hit_points(state, ruleset_catalog, target)
                .is_ok_and(|(hit_points, _)| hit_points > 0)
            && within_melee_duel_range_at_target(combat, target)
            && !condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog)
    }) else {
        return false;
    };
    let Some(character) = state
        .player_character
        .as_ref()
        .filter(|character| character.hp > 0)
    else {
        return false;
    };
    let Ok(derived) = derive_current_character(state, ruleset_catalog) else {
        return false;
    };
    let strength_modifier = match configured_ability_modifier(derived.as_ref(), Ability::Strength) {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(character.abilities.strength)),
        Err(_) => return false,
    };
    if replayed_unarmed_strike_damage(
        state,
        ruleset_catalog,
        events,
        damage_event_index,
        strength_modifier,
    ) != Some(adjustment.rolled_damage)
    {
        return false;
    }
    let level = state.character.as_ref().map_or(
        character.level,
        crate::character_model::CharacterAggregate::total_level,
    );
    let Ok(attack_modifier) = apply_exhaustion_d20_penalty(
        strength_modifier.saturating_add(i16::from(proficiency_bonus(level))),
        exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player),
    ) else {
        return false;
    };
    let target_base_ac = match target {
        CombatTarget::Enemy => Some(combat.setup.enemy_ac),
        CombatTarget::AdditionalOpponent(id) => combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .map(|opponent| opponent.armor_class),
        CombatTarget::Player | CombatTarget::Ally(_) => None,
    };
    let Some(target_base_ac) = target_base_ac else {
        return false;
    };
    let attack_mode = unarmed_strike_attack_mode_at_target(state, ruleset_catalog, target);
    let Ok(target_ac) = duel_armor_class(target_base_ac, combat, ruleset_catalog, target) else {
        return false;
    };
    unarmed_strike_attack_roll_is_valid(
        state,
        events,
        damage_event_index,
        attack_modifier,
        attack_mode,
        target_ac,
    )
}
