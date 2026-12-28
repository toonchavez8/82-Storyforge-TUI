//! Replay validation for Vex's next-attack Advantage condition.

use super::super::{ReplayContext, ReplayStep};
use super::{
    opponent_is_living, player_mastery_attack_index, positive_damage_to_target,
    selected_weapon_matches_mastery,
};
use crate::{
    CombatCondition, CombatTarget, ConditionTag, EquipmentSlot, GameEvent, RollMode,
    RulesetCatalog, WeaponMasteryProperty,
};

struct VexEventContract<'event> {
    slot: EquipmentSlot,
    weapon_id: &'event crate::ContentId,
    attack_target: CombatTarget,
    condition: &'event CombatCondition,
}

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let GameEvent::CombatWeaponMasteryVexApplied {
        slot,
        weapon,
        attack_target,
        condition,
    } = event
    else {
        unreachable!("Vex replay received a different event")
    };
    let state = &mut *context.state;
    let contract = VexEventContract {
        slot: *slot,
        weapon_id: weapon,
        attack_target: attack_target.unwrap_or(CombatTarget::Enemy),
        condition,
    };
    if !vex_application_is_valid(
        state,
        context.events,
        event_index,
        context.ruleset_catalog,
        &contract,
    ) {
        return ReplayStep::SkipCleanup;
    }
    if let Some(combat) = state.combat.as_mut() {
        combat.conditions.retain(|active| {
            active.target != CombatTarget::Player || active.condition != condition.condition
        });
        combat.conditions.push(condition.clone());
        combat.vex_condition = Some(condition.condition.clone());
        combat.vex_target = Some(contract.attack_target);
    }
    ReplayStep::Applied
}

fn vex_application_is_valid(
    state: &crate::GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    contract: &VexEventContract<'_>,
) -> bool {
    let Some(attack_index) =
        player_mastery_attack_index(events, event_index, contract.attack_target, contract.slot)
    else {
        return false;
    };
    let hit_dealt_positive_damage =
        positive_damage_to_target(events, attack_index, event_index, contract.attack_target);
    let not_already_applied_for_attack = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasteryVexApplied { .. }));
    let selected_weapon = selected_weapon_matches_mastery(
        state,
        catalog,
        contract.weapon_id,
        contract.slot,
        WeaponMasteryProperty::Vex,
    );
    let vex_condition_matches = catalog.conditions.iter().any(|definition| {
        definition.id == contract.condition.condition
            && definition
                .tags
                .contains(&ConditionTag::AdvantageOnNextAttack)
            && definition.attack_rolls_by == Some(RollMode::Advantage)
            && definition.attack_rolls_against.is_none()
    });
    let expected_condition = CombatCondition {
        appearance_description: None,
        target: CombatTarget::Player,
        condition: contract.condition.condition.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 2,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    };
    hit_dealt_positive_damage
        && not_already_applied_for_attack
        && selected_weapon
        && vex_condition_matches
        && *contract.condition == expected_condition
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none())
        && opponent_is_living(state, contract.attack_target)
}
