//! Replay validation for Sap's next-attack disadvantage condition.

use super::super::{ReplayContext, ReplayStep};
use super::{opponent_is_living, player_mastery_attack_index, selected_weapon_matches_mastery};
use crate::{CombatCondition, EquipmentSlot, GameEvent, RulesetCatalog, WeaponMasteryProperty};

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let GameEvent::CombatWeaponMasterySapApplied {
        slot,
        weapon,
        condition,
    } = event
    else {
        unreachable!("Sap replay received a different event")
    };
    let state = &mut *context.state;
    let catalog = context.ruleset_catalog;
    if !sap_application_is_valid(
        state,
        context.events,
        event_index,
        catalog,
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

fn sap_application_is_valid(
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
    let hit_dealt_damage = events[attack_index + 1..event_index].iter().any(|event| {
        matches!(
            event,
            GameEvent::CombatDamageApplied {
                target,
                remaining_hp,
                ..
            } if *target == condition.target && *remaining_hp > 0
        )
    });
    let not_already_applied_for_attack = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasterySapApplied { .. }));
    let selected_weapon = selected_weapon_matches_mastery(
        state,
        catalog,
        weapon_id,
        slot,
        WeaponMasteryProperty::Sap,
    );
    let sap_condition_matches = catalog.conditions.iter().any(|definition| {
        definition.id == condition.condition
            && definition
                .tags
                .contains(&crate::ConditionTag::DisadvantageOnNextAttack)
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
    hit_dealt_damage
        && not_already_applied_for_attack
        && selected_weapon
        && sap_condition_matches
        && *condition == expected_condition
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        && opponent_is_living(state, condition.target)
}
