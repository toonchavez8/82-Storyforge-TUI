//! Calculate and validate unarmed and weapon attack damage.

use super::{
    Ability, CombatAction, CombatTarget, GameEvent, GameState, RulesetCatalog, ability_modifier,
    apply_exhaustion_d20_penalty, condition_prevents_actions, configured_ability_modifier,
    derive_current_character, duel_armor_class, exhaustion_effects_for_target, proficiency_bonus,
    replayed_unarmed_strike_damage, unarmed_strike_attack_mode,
    unarmed_strike_attack_roll_is_valid, within_melee_duel_range,
};

pub(super) fn unarmed_strike_damage_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    events: &[GameEvent],
    damage_event_index: usize,
    adjustment: &crate::CombatDamageAdjustment,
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
            && combat.enemy_hp > 0
            && within_melee_duel_range(combat)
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
    let attack_mode = unarmed_strike_attack_mode(state, ruleset_catalog);
    let Ok(enemy_ac) = duel_armor_class(
        combat.setup.enemy_ac,
        combat,
        ruleset_catalog,
        CombatTarget::Enemy,
    ) else {
        return false;
    };
    unarmed_strike_attack_roll_is_valid(
        state,
        events,
        damage_event_index,
        attack_modifier,
        attack_mode,
        enemy_ac,
    )
}
