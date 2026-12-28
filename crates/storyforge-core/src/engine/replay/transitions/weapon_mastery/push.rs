//! Replay validation for forced movement from the Push weapon mastery.

use super::super::super::super::{
    CombatAction, CombatActor, CombatTarget, GameEvent, GameState, RulesetCatalog,
    equipped_weapon_item_in_slot,
};
use super::super::{ReplayContext, ReplayStep};
use crate::{CreatureSize, EquipmentSlot, WeaponMasteryProperty};

struct PushEventContract<'event> {
    slot: EquipmentSlot,
    weapon_id: &'event crate::ContentId,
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
    ReplayStep::Applied
}

fn push_application_is_valid(
    state: &GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    contract: &PushEventContract<'_>,
) -> bool {
    let weapon_action = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded
                | CombatAction::WeaponStrikeWithOffhand
                | CombatAction::WeaponThrow,
        })
    );
    let Some((attack_index, attack_hit)) =
        events[..event_index]
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, event)| match event {
                GameEvent::CombatAttackResolved { attacker, hit, .. } => {
                    Some((index, *attacker == CombatActor::Player && *hit))
                }
                _ => None,
            })
    else {
        return false;
    };
    let previous_attack_index = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatAttackResolved { .. }));
    let offhand_started_after_previous_attack = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatOffhandAttackStarted))
        .is_some_and(|offhand_index| {
            previous_attack_index.is_none_or(|previous_index| offhand_index > previous_index)
        });
    let expected_slot = if offhand_started_after_previous_attack {
        EquipmentSlot::OffhandWeapon
    } else {
        EquipmentSlot::Weapon
    };
    let no_duplicate_push = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasteryPushApplied { .. }));
    let selected_weapon = state.character.as_ref().is_some_and(|character| {
        crate::weapon_mastery::character_mastered_weapon(character, catalog, contract.weapon_id)
    });
    let weapon_matches =
        equipped_weapon_item_in_slot(state, catalog, contract.slot).is_some_and(|item| {
            item.id == *contract.weapon_id
                && item
                    .weapon_profile
                    .as_ref()
                    .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Push))
        });
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(opponent) = combat.setup.opponent else {
        return false;
    };
    let Some(size) = opponent.size else {
        return false;
    };
    let expected_current = opponent
        .distance_feet
        .saturating_add(crate::weapon_mastery::PUSH_DISTANCE_FEET);
    let expected_pushed = expected_current.saturating_sub(opponent.distance_feet);

    weapon_action
        && attack_hit
        && expected_slot == contract.slot
        && no_duplicate_push
        && selected_weapon
        && weapon_matches
        && size <= CreatureSize::Large
        && contract.previous_distance_feet == opponent.distance_feet
        && contract.pushed_feet == expected_pushed
        && contract.pushed_feet > 0
        && contract.current_distance_feet == expected_current
        && combat.outcome.is_none()
        && combat.enemy_hp > 0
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
                GameEvent::CombatDamageApplied {
                    target: CombatTarget::Enemy,
                    remaining_hp: 0,
                    ..
                }
            )
        })
}
