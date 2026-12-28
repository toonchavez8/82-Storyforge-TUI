//! Replay validation for Vex's next-attack Advantage condition.

use super::super::super::super::equipped_weapon_item_in_slot;
use super::super::{ReplayContext, ReplayStep};
use crate::{
    CombatAction, CombatActor, CombatCondition, CombatTarget, ConditionTag, EquipmentSlot,
    GameEvent, RollMode, RulesetCatalog, WeaponMasteryProperty,
};

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let GameEvent::CombatWeaponMasteryVexApplied {
        slot,
        weapon,
        condition,
    } = event
    else {
        unreachable!("Vex replay received a different event")
    };
    let state = &mut *context.state;
    if !vex_application_is_valid(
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
            active.target != CombatTarget::Player || active.condition != condition.condition
        });
        combat.conditions.push(condition.clone());
    }
    ReplayStep::Applied
}

fn vex_application_is_valid(
    state: &crate::GameState,
    events: &[GameEvent],
    event_index: usize,
    catalog: &RulesetCatalog,
    slot: EquipmentSlot,
    weapon_id: &crate::ContentId,
    condition: &CombatCondition,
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
    let hit_dealt_positive_damage = events[attack_index + 1..event_index].iter().any(|event| {
        matches!(
            event,
            GameEvent::CombatDamageApplied {
                target: CombatTarget::Enemy,
                amount,
                remaining_hp,
                ..
            } if *amount > 0 && *remaining_hp > 0
        )
    });
    let not_already_applied_for_attack = !events[attack_index + 1..event_index]
        .iter()
        .any(|event| matches!(event, GameEvent::CombatWeaponMasteryVexApplied { .. }));
    let selected_weapon = state.character.as_ref().is_some_and(|character| {
        crate::weapon_mastery::character_mastered_weapon(character, catalog, weapon_id)
    });
    let weapon_matches = equipped_weapon_item_in_slot(state, catalog, slot).is_some_and(|item| {
        item.id == *weapon_id
            && item
                .weapon_profile
                .as_ref()
                .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Vex))
    });
    let vex_condition_matches = catalog.conditions.iter().any(|definition| {
        definition.id == condition.condition
            && definition
                .tags
                .contains(&ConditionTag::AdvantageOnNextAttack)
            && definition.attack_rolls_by == Some(RollMode::Advantage)
            && definition.attack_rolls_against.is_none()
    });
    let expected_condition = CombatCondition {
        appearance_description: None,
        target: CombatTarget::Player,
        condition: condition.condition.clone(),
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
    weapon_action
        && attack_hit
        && expected_slot == slot
        && hit_dealt_positive_damage
        && not_already_applied_for_attack
        && selected_weapon
        && weapon_matches
        && vex_condition_matches
        && *condition == expected_condition
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.outcome.is_none() && combat.enemy_hp > 0)
}
