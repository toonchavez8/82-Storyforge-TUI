//! Range and exact-instance lifecycle for thrown weapons in duel combat.

use super::{
    CombatState, CombatTarget, GameEvent, GameState, InventoryRules, RulesetCatalog,
    condition_prevents_actions, duel_attack_cover, equipped_weapon_item_in_slot,
};
use crate::{DroppedDuelObject, DuelObjectDirection, HeldDuelObject};

/// Checks a thrown weapon's authored long range without treating it as melee.
pub(super) fn within_thrown_weapon_range(
    combat: &CombatState,
    profile: &crate::WeaponProfile,
) -> bool {
    profile.thrown_range.is_some_and(|range| {
        combat
            .setup
            .movement
            .is_some_and(crate::combat::DuelMovement::is_valid)
            && combat
                .setup
                .opponent
                .is_some_and(|opponent| opponent.distance_feet <= range.long_feet)
    })
}

/// Whether the currently equipped weapon can be thrown at the visible opponent.
pub(super) fn thrown_weapon_throw_available(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(item) =
        equipped_weapon_item_in_slot(state, ruleset_catalog, crate::EquipmentSlot::Weapon)
    else {
        return false;
    };
    let Some(profile) = item.weapon_profile.as_ref() else {
        return false;
    };
    let Some(instance_id) = state.equipment.equipped_in(crate::EquipmentSlot::Weapon) else {
        return false;
    };
    let removable = state
        .inventory
        .unique_items()
        .get(&instance_id)
        .is_some_and(|instance| {
            !state
                .inventory
                .quest_items()
                .contains(&instance.definition_id)
                && !state.equipment.attuned_items().contains(&instance_id)
        });
    combat.outcome.is_none()
        && combat.enemy_hp > 0
        && combat.pending_enemy_attack.is_none()
        && combat.pending_enemy_spell.is_none()
        && state
            .player_character
            .as_ref()
            .is_some_and(|character| character.hp > 0)
        && duel_attack_cover(combat, CombatTarget::Player, CombatTarget::Enemy)
            != crate::Cover::Full
        && !condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog)
        && removable
        && within_thrown_weapon_range(combat, profile)
}

/// Builds the exact dropped-object snapshot for an equipped thrown weapon.
pub(super) fn dropped_thrown_weapon(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Option<DroppedDuelObject> {
    let instance_id = state.equipment.equipped_in(crate::EquipmentSlot::Weapon)?;
    let instance = state.inventory.unique_items().get(&instance_id)?.clone();
    let item = ruleset_catalog
        .items
        .iter()
        .find(|item| item.id == instance.definition_id)?;
    let profile = item.weapon_profile.as_ref()?;
    if profile.thrown_range.is_none()
        || state
            .inventory
            .quest_items()
            .contains(&instance.definition_id)
        || state.equipment.attuned_items().contains(&instance_id)
    {
        return None;
    }
    let id = crate::ContentId::new(format!("duel.thrown.instance-{}", instance_id.0)).ok()?;
    Some(DroppedDuelObject {
        object: HeldDuelObject {
            id,
            title: instance
                .custom_name
                .clone()
                .unwrap_or_else(|| item.title.clone()),
            inventory_item: Some(instance.definition_id.clone()),
            disarm_advantage_expires_after_round: None,
        },
        distance_from_enemy_feet: 0,
        direction: DuelObjectDirection::AtFeet,
        blocked_by_opaque_covering: false,
        player_item: Some(instance),
    })
}

/// Returns a thrown weapon the player can pick up as a free object interaction.
pub(super) fn recoverable_thrown_weapon(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    object_index: u16,
) -> Option<DroppedDuelObject> {
    let combat = state.combat.as_ref()?;
    if combat.outcome.is_some()
        || state
            .player_character
            .as_ref()
            .is_none_or(|character| character.hp <= 0)
        || condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog)
        || combat
            .setup
            .opponent
            .is_none_or(|opponent| opponent.distance_feet > 5)
    {
        return None;
    }
    let object = combat.dropped_objects.get(usize::from(object_index))?;
    if object.distance_from_enemy_feet != 0
        || object.direction != DuelObjectDirection::AtFeet
        || object.player_item.is_none()
    {
        return None;
    }
    let mut inventory = state.inventory.clone();
    inventory
        .restore_unique_item(object.player_item.clone()?, inventory_rules)
        .ok()?;
    Some(object.clone())
}

/// Creates a throw event after its attack has used the still-equipped profile.
pub(super) fn throw_event(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Option<GameEvent> {
    let object = dropped_thrown_weapon(state, ruleset_catalog)?;
    Some(GameEvent::CombatWeaponThrown { object })
}

/// Returns whether the action's current weapon and range authorize its drop.
pub(super) fn throw_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    object: &DroppedDuelObject,
) -> bool {
    matches!(
        state.combat.as_ref(),
        Some(combat)
            if combat.outcome.is_none()
                && state.player_character.as_ref().is_some_and(|character| character.hp > 0)
                && duel_attack_cover(combat, CombatTarget::Player, CombatTarget::Enemy)
                    != crate::Cover::Full
                && equipped_weapon_item_in_slot(
                    state,
                    ruleset_catalog,
                    crate::EquipmentSlot::Weapon,
                )
                .and_then(|item| item.weapon_profile.as_ref())
                .is_some_and(|profile| within_thrown_weapon_range(combat, profile))
    ) && dropped_thrown_weapon(state, ruleset_catalog).as_ref() == Some(object)
}

/// Checks that a pickup event still targets the same in-range dropped instance.
pub(super) fn recovery_is_valid(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    object_index: u16,
    object: &DroppedDuelObject,
) -> bool {
    recoverable_thrown_weapon(state, ruleset_catalog, inventory_rules, object_index).as_ref()
        == Some(object)
}

/// Replays a validated throw by removing the item from equipment and inventory.
pub(super) fn apply_throw_event(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    events: &[GameEvent],
    object: &DroppedDuelObject,
) {
    let declared = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: crate::CombatAction::WeaponThrow
        })
    );
    if !declared || !throw_is_valid(state, ruleset_catalog, object) {
        return;
    }
    let Some(instance) = object.player_item.as_ref() else {
        return;
    };
    let mut inventory = state.inventory.clone();
    let mut equipment = state.equipment.clone();
    if equipment.unequip(instance.instance_id).is_err() {
        return;
    }
    let Ok(removed) = inventory.remove_unique_item(instance.instance_id, inventory_rules) else {
        return;
    };
    if removed != *instance {
        return;
    }
    let Some(combat) = state.combat.as_mut() else {
        return;
    };
    if combat
        .dropped_objects
        .iter()
        .any(|dropped| dropped.object.id == object.object.id)
    {
        return;
    }
    state.inventory = inventory;
    state.equipment = equipment;
    combat.dropped_objects.push(object.clone());
}

/// Replays a valid pickup while preserving the thrown weapon's instance ID.
pub(super) fn apply_recovery_event(
    state: &mut GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    events: &[GameEvent],
    object_index: u16,
    object: &DroppedDuelObject,
) {
    let declared = matches!(
        events.first(),
        Some(GameEvent::CombatActionDeclared {
            action: crate::CombatAction::RecoverThrownWeapon { object_index: index }
        }) if *index == object_index
    );
    if !declared
        || !recovery_is_valid(
            state,
            ruleset_catalog,
            inventory_rules,
            object_index,
            object,
        )
    {
        return;
    }
    let Some(instance) = object.player_item.clone() else {
        return;
    };
    let mut inventory = state.inventory.clone();
    if inventory
        .restore_unique_item(instance, inventory_rules)
        .is_err()
    {
        return;
    }
    let Some(combat) = state.combat.as_mut() else {
        return;
    };
    combat.dropped_objects.remove(usize::from(object_index));
    state.inventory = inventory;
}
