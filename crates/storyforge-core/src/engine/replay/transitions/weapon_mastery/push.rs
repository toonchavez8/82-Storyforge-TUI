//! Replay validation for forced movement from the Push weapon mastery.

use super::super::super::super::{CombatActor, CombatTarget, GameEvent, GameState, RulesetCatalog};
use super::super::{ReplayContext, ReplayStep};
use super::{opponent_is_living, player_mastery_attack_index, selected_weapon_matches_mastery};
use crate::{CreatureSize, EquipmentSlot, WeaponMasteryProperty};

struct PushEventContract<'event> {
    slot: EquipmentSlot,
    weapon_id: &'event crate::ContentId,
    target: CombatTarget,
    previous_distance_feet: u16,
    pushed_feet: u16,
    current_distance_feet: u16,
}

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let GameEvent::CombatWeaponMasteryPushApplied {
        slot,
        weapon,
        target,
        previous_distance_feet,
        pushed_feet,
        current_distance_feet,
    } = event
    else {
        unreachable!("Push replay received a different event")
    };
    let contract = PushEventContract {
        slot: *slot,
        weapon_id: weapon,
        target: target.unwrap_or(CombatTarget::Enemy),
        previous_distance_feet: *previous_distance_feet,
        pushed_feet: *pushed_feet,
        current_distance_feet: *current_distance_feet,
    };
    if !push_application_is_valid(
        context.state,
        context.events,
        event_index,
        context.ruleset_catalog,
        &contract,
    ) {
        return ReplayStep::SkipCleanup;
    }

    if let Some(combat) = context.state.combat.as_mut() {
        match contract.target {
            CombatTarget::Enemy => {
                if let Some(opponent) = combat.setup.opponent.as_mut() {
                    opponent.distance_feet = *current_distance_feet;
                }
                if let Some(field) = combat.battlefield.as_mut() {
                    field.duel_moved(
                        CombatActor::Enemy,
                        *previous_distance_feet,
                        *current_distance_feet,
                    );
                }
            }
            CombatTarget::AdditionalOpponent(id) => {
                let pushed_position = combat.battlefield.as_mut().and_then(|field| {
                    field.opponent_target_moved(
                        CombatTarget::AdditionalOpponent(id),
                        *previous_distance_feet,
                        *current_distance_feet,
                    )
                });
                if let Some(opponent) = combat
                    .setup
                    .additional_opponents
                    .iter_mut()
                    .find(|opponent| opponent.id == id)
                {
                    let pushed_feet = contract.pushed_feet;
                    let side = opponent.position_feet.signum();
                    opponent.position_feet = pushed_position.unwrap_or_else(|| {
                        opponent
                            .position_feet
                            .saturating_add(side.saturating_mul(i32::from(pushed_feet)))
                    });
                    opponent.targeting.distance_feet = *current_distance_feet;
                }
            }
            CombatTarget::Player | CombatTarget::Ally(_) => {}
        }
    }
    ReplayStep::Applied
}

fn push_application_is_valid(
    state: &GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    contract: &PushEventContract<'_>,
) -> bool {
    let Some(attack_index) =
        player_mastery_attack_index(events, event_index, contract.target, contract.slot)
    else {
        return false;
    };
    let no_duplicate_push = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasteryPushApplied { .. }));
    let weapon_matches = selected_weapon_matches_mastery(
        state,
        catalog,
        contract.weapon_id,
        contract.slot,
        WeaponMasteryProperty::Push,
    );
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let (size, previous_distance_feet, remaining_hp) = match contract.target {
        CombatTarget::Enemy => {
            let Some(opponent) = combat.setup.opponent else {
                return false;
            };
            (opponent.size, opponent.distance_feet, combat.enemy_hp)
        }
        CombatTarget::AdditionalOpponent(id) => {
            let Some(opponent) = combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
            else {
                return false;
            };
            let Some(runtime) = combat
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
            else {
                return false;
            };
            (
                opponent.targeting.size,
                opponent.targeting.distance_feet,
                runtime.hit_points,
            )
        }
        CombatTarget::Player | CombatTarget::Ally(_) => return false,
    };
    let Some(size) = size else {
        return false;
    };
    let expected_current =
        previous_distance_feet.saturating_add(crate::weapon_mastery::PUSH_DISTANCE_FEET);
    let expected_pushed = expected_current.saturating_sub(previous_distance_feet);
    no_duplicate_push
        && weapon_matches
        && size <= CreatureSize::Large
        && contract.previous_distance_feet == previous_distance_feet
        && contract.pushed_feet == expected_pushed
        && contract.pushed_feet > 0
        && contract.current_distance_feet == expected_current
        && combat.outcome.is_none()
        && remaining_hp > 0
        && opponent_is_living(state, contract.target)
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_attack.is_none())
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_enemy_spell.is_none())
        && !events[attack_index + 1..event_index].iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatDamageApplied { target, remaining_hp: 0, .. }
                    if *target == contract.target
            )
        })
}
