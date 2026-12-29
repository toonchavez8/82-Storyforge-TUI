//! Replay-check weapon mastery effects that change combat conditions.

mod push;
mod sap;
mod slow;
mod topple;
mod vex;

use super::{ReplayContext, ReplayStep};
use crate::{
    CombatAction, CombatActor, CombatTarget, ContentId, EquipmentSlot, GameEvent, GameState,
    RulesetCatalog, WeaponMasteryProperty,
};

use super::super::super::equipped_weapon_item_in_slot;

/// Finds the successful player strike that a mastery snapshot is allowed to follow.
///
/// The event stream carries both the stable target and the equipped slot so replay
/// can reject a mastery effect detached from its triggering attack.
pub(super) fn player_mastery_attack_index(
    events: &[GameEvent],
    event_index: usize,
    target: CombatTarget,
    slot: EquipmentSlot,
) -> Option<usize> {
    let weapon_action = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded
                | CombatAction::WeaponStrikeWithOffhand
                | CombatAction::CleaveExtraAttack
                | CombatAction::WeaponThrow,
        })
    );
    if !weapon_action {
        return None;
    }

    let attack_index = events[..event_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatAttackResolved { .. }))?;
    if !matches!(
        events.get(attack_index),
        Some(GameEvent::CombatAttackResolved {
            attacker: CombatActor::Player,
            hit: true,
            ..
        })
    ) || events
        .get(attack_index)
        .and_then(GameEvent::combat_attack_target)
        != Some(target)
    {
        return None;
    }

    let previous_attack_index = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatAttackResolved { .. }));
    let offhand_started_after_previous_attack = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatOffhandAttackStarted))
        .is_some_and(|offhand_index| {
            previous_attack_index.is_none_or(|previous_index| offhand_index > previous_index)
        });
    let expected_slot = events[..attack_index]
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::CombatCleaveAttackStarted { slot, .. } => Some(*slot),
            _ => None,
        })
        .unwrap_or(if offhand_started_after_previous_attack {
            EquipmentSlot::OffhandWeapon
        } else {
            EquipmentSlot::Weapon
        });
    (expected_slot == slot).then_some(attack_index)
}

/// Checks that the event names the selected, equipped weapon and its mastery.
pub(super) fn selected_weapon_matches_mastery(
    state: &GameState,
    catalog: &RulesetCatalog,
    weapon_id: &ContentId,
    slot: EquipmentSlot,
    mastery: WeaponMasteryProperty,
) -> bool {
    state.character.as_ref().is_some_and(|character| {
        crate::weapon_mastery::character_mastered_weapon(character, catalog, weapon_id)
    }) && equipped_weapon_item_in_slot(state, catalog, slot).is_some_and(|item| {
        item.id == *weapon_id
            && item
                .weapon_profile
                .as_ref()
                .is_some_and(|profile| profile.mastery == Some(mastery))
    })
}

/// Checks for positive damage to the target before its mastery snapshot.
pub(super) fn positive_damage_to_target(
    events: &[GameEvent],
    attack_index: usize,
    event_index: usize,
    target: CombatTarget,
) -> bool {
    events[attack_index + 1..event_index].iter().any(|event| {
        matches!(
            event,
            GameEvent::CombatDamageApplied {
                target: damaged,
                amount,
                remaining_hp,
                ..
            } if *damaged == target && *amount > 0 && *remaining_hp > 0
        )
    })
}

/// Checks that a mastery opponent still belongs to the active encounter.
pub(super) fn opponent_is_living(state: &GameState, target: CombatTarget) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    match target {
        CombatTarget::Enemy => combat.enemy_hp > 0,
        CombatTarget::AdditionalOpponent(id) => combat
            .additional_opponents
            .iter()
            .any(|opponent| opponent.id == id && opponent.hit_points > 0),
        CombatTarget::Player | CombatTarget::Ally(_) => false,
    }
}

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    match event {
        GameEvent::CombatWeaponMasterySapApplied { .. } => sap::apply(context, event_index, event),
        GameEvent::CombatWeaponMasterySlowApplied { .. } => {
            slow::apply(context, event_index, event)
        }
        GameEvent::CombatWeaponMasteryVexApplied { .. } => vex::apply(context, event_index, event),
        GameEvent::CombatWeaponMasteryToppleResolved { .. } => {
            topple::apply(context, event_index, event)
        }
        GameEvent::CombatWeaponMasteryPushApplied { .. } => {
            push::apply(context, event_index, event)
        }
        _ => unreachable!("weapon mastery replay received a different event"),
    }
}
