//! Validate Cleave opportunities against the saved weapon and battlefield.
//!
//! Keeping target discovery here gives the action resolver, preview API, and
//! event replay one definition of adjacency, reach, equipment, and mastery.

use crate::{
    BattlefieldActor, CombatAction, CombatState, CombatTarget, EquipmentSlot, GameEvent, GameState,
    ItemDefinition, RulesetCatalog, WeaponMasteryProperty, WeaponProfile,
};

/// Appends the replay-checked choice when a hit has a legal second target.
pub(super) fn append_cleave_offer(
    state: &GameState,
    combat: &CombatState,
    catalog: &RulesetCatalog,
    events: &mut Vec<GameEvent>,
) -> bool {
    if combat.pending_cleave_attack.is_some() || combat.cleave_used_round == Some(combat.round) {
        return false;
    }
    let Some((source_target, weapon, slot)) =
        cleave_trigger_in_events(state, catalog, events, events.len())
    else {
        return false;
    };
    if cleave_targets_for_weapon(state, combat, source_target, &weapon, slot, catalog).is_empty() {
        return false;
    }
    events.push(GameEvent::CombatCleaveAttackOffered {
        source_target,
        weapon,
        slot,
    });
    true
}

/// Returns the equipped weapon profile when its Cleave mastery is selected.
pub(super) fn selected_cleave_weapon<'a>(
    state: &'a GameState,
    catalog: &'a RulesetCatalog,
    weapon: &crate::ContentId,
    slot: EquipmentSlot,
) -> Option<(&'a ItemDefinition, &'a WeaponProfile)> {
    let character = state.character.as_ref()?;
    let item = super::equipped_weapon_item_in_slot(state, catalog, slot)?;
    if item.id != *weapon
        || !item
            .weapon_profile
            .as_ref()
            .is_some_and(|profile| profile.mastery == Some(WeaponMasteryProperty::Cleave))
        || !crate::weapon_mastery::character_mastered_weapon(character, catalog, weapon)
    {
        return None;
    }
    Some((item, item.weapon_profile.as_ref()?))
}

/// Lists living, distinct opponents adjacent to the hit target and reachable by the same weapon.
pub(super) fn cleave_targets_for_weapon(
    state: &GameState,
    combat: &CombatState,
    source_target: CombatTarget,
    weapon: &crate::ContentId,
    slot: EquipmentSlot,
    catalog: &RulesetCatalog,
) -> Vec<CombatTarget> {
    let Some((_, profile)) = selected_cleave_weapon(state, catalog, weapon, slot) else {
        return Vec::new();
    };
    let Some(battlefield) = combat.battlefield.as_ref() else {
        return Vec::new();
    };
    let source_actor = BattlefieldActor::from(source_target);
    let player_actor = BattlefieldActor::Player;

    std::iter::once(CombatTarget::Enemy)
        .chain(
            combat
                .setup
                .additional_opponents
                .iter()
                .map(|opponent| CombatTarget::AdditionalOpponent(opponent.id)),
        )
        .filter(|target| *target != source_target && target_is_living(combat, *target))
        .filter(|target| {
            let target_actor = BattlefieldActor::from(*target);
            battlefield
                .distance(&source_actor, &target_actor)
                .is_some_and(|distance| distance <= 5)
                && super::within_weapon_duel_range_at_target(combat, profile, *target)
                && combat.cover_between_actors(&player_actor, &target_actor) != crate::Cover::Full
        })
        .collect()
}

/// Returns the pending extra-attack targets if the saved weapon remains eligible.
pub(super) fn pending_cleave_targets(
    state: &GameState,
    combat: &CombatState,
    catalog: &RulesetCatalog,
) -> Vec<CombatTarget> {
    let Some(pending) = combat.pending_cleave_attack.as_ref() else {
        return Vec::new();
    };
    if combat.cleave_used_round == Some(combat.round) {
        return Vec::new();
    }
    cleave_targets_for_weapon(
        state,
        combat,
        pending.source_target,
        &pending.weapon,
        pending.slot,
        catalog,
    )
}

/// Finds a successful, selected Cleave weapon attack in the current event batch.
pub(super) fn cleave_trigger_in_events(
    state: &GameState,
    catalog: &RulesetCatalog,
    events: &[GameEvent],
    before_event: usize,
) -> Option<(CombatTarget, crate::ContentId, EquipmentSlot)> {
    (0..before_event).rev().find_map(|attack_index| {
        if !matches!(
            events.get(attack_index),
            Some(GameEvent::CombatAttackResolved { .. })
        ) {
            return None;
        }
        cleave_trigger_at(state, catalog, events, attack_index)
    })
}

fn cleave_trigger_at(
    state: &GameState,
    catalog: &RulesetCatalog,
    events: &[GameEvent],
    attack_index: usize,
) -> Option<(CombatTarget, crate::ContentId, EquipmentSlot)> {
    let allowed_action = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: CombatAction::WeaponStrike
                | CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
                | CombatAction::WeaponStrikeVersatileTwoHanded
                | CombatAction::WeaponStrikeWithOffhand
        })
    );
    if !allowed_action {
        return None;
    }
    let GameEvent::CombatAttackResolved {
        attacker: crate::CombatActor::Player,
        target: Some(target),
        hit: true,
        ..
    } = events.get(attack_index)?
    else {
        return None;
    };

    // Offhand attacks are marked after the last main-hand attack in the batch.
    let previous_attack = events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatAttackResolved { .. }));
    let slot = if events[..attack_index]
        .iter()
        .rposition(|event| matches!(event, GameEvent::CombatOffhandAttackStarted))
        .is_some_and(|offhand_index| previous_attack.is_none_or(|index| offhand_index > index))
    {
        EquipmentSlot::OffhandWeapon
    } else {
        EquipmentSlot::Weapon
    };
    let item = super::equipped_weapon_item_in_slot(state, catalog, slot)?;
    selected_cleave_weapon(state, catalog, &item.id, slot)?;
    Some((*target, item.id.clone(), slot))
}

/// Checks whether an encounter target has positive saved hit points.
pub(super) fn target_is_living(combat: &CombatState, target: CombatTarget) -> bool {
    match target {
        CombatTarget::Player => false,
        CombatTarget::Enemy => combat.enemy_hp > 0,
        CombatTarget::AdditionalOpponent(id) => combat
            .additional_opponents
            .iter()
            .any(|opponent| opponent.id == id && opponent.hit_points > 0),
        CombatTarget::Ally(id) => combat
            .allies
            .iter()
            .any(|ally| ally.id == id && ally.hit_points > 0),
    }
}
