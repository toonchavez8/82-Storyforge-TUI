//! Replay validation for Slow's one-turn movement reduction.

use super::super::{ReplayContext, ReplayStep};
use super::{opponent_is_living, player_mastery_attack_index, selected_weapon_matches_mastery};
use crate::{CombatCondition, EquipmentSlot, GameEvent, RulesetCatalog, WeaponMasteryProperty};

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let GameEvent::CombatWeaponMasterySlowApplied {
        slot,
        weapon,
        condition,
    } = event
    else {
        unreachable!("Slow replay received a different event")
    };
    let state = &mut *context.state;
    if !slow_application_is_valid(
        state,
        context.events,
        event_index,
        context.ruleset_catalog,
        *slot,
        weapon,
        condition,
    ) {
        return ReplayStep::SkipCleanup;
    }
    if let Some(combat) = state.combat.as_mut() {
        combat.conditions.retain(|active| {
            active.target != condition.target || active.condition != condition.condition
        });
        combat.conditions.push(condition.clone());
    }
    ReplayStep::Applied
}

fn slow_application_is_valid(
    state: &crate::GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    slot: EquipmentSlot,
    weapon_id: &crate::ContentId,
    condition: &CombatCondition,
) -> bool {
    let Some(attack_index) =
        player_mastery_attack_index(events, event_index, condition.target, slot)
    else {
        return false;
    };
    let hit_dealt_positive_damage =
        super::positive_damage_to_target(events, attack_index, event_index, condition.target);
    let not_already_applied_for_attack = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasterySlowApplied { .. }));
    let selected_weapon = selected_weapon_matches_mastery(
        state,
        catalog,
        weapon_id,
        slot,
        WeaponMasteryProperty::Slow,
    );
    let slow_condition_matches = catalog.conditions.iter().any(|definition| {
        definition.id == condition.condition
            && definition.title == "Slow"
            && definition.movement_restriction == Some(crate::MovementRestriction::ReducedBy(10))
    });
    let expected_condition = CombatCondition {
        appearance_description: None,
        target: condition.target,
        condition: condition.condition.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 1,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    };
    hit_dealt_positive_damage
        && not_already_applied_for_attack
        && selected_weapon
        && slow_condition_matches
        && *condition == expected_condition
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        && opponent_is_living(state, condition.target)
}
