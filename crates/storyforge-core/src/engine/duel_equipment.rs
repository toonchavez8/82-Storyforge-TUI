//! Resolve duel posture, speed, range, and equipment.

use super::{
    CombatActor, CombatCondition, CombatOutcome, CombatState, CombatTarget, GameEvent, GameState,
    RulesetCatalog, apply_exhaustion_speed, condition_has_tag, configured_derived_value,
    derive_current_character, exhaustion_effects_for_target, restricted_movement_speed,
};

pub(super) fn is_prone(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> bool {
    conditions.iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && condition_has_tag(ruleset, &active.condition, crate::ConditionTag::Prone)
    })
}

pub(super) fn player_duel_speed(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
) -> Result<u16, String> {
    let derived = derive_current_character(state, ruleset)?;
    let base_speed = configured_derived_value(derived.as_ref(), "core.derived.speed").unwrap_or(30);
    let base_speed = u16::try_from(base_speed.max(0))
        .map_err(|_| "player speed exceeds the supported range".to_owned())?;
    let base_speed = apply_exhaustion_speed(
        base_speed,
        exhaustion_effects_for_target(state, ruleset, CombatTarget::Player),
    );
    Ok(restricted_movement_speed(
        &combat.conditions,
        ruleset,
        CombatTarget::Player,
        base_speed,
    ))
}

pub(super) fn duel_stand_cost(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
) -> Result<u16, String> {
    if combat.outcome.is_some() {
        return Err("the duel has already ended".to_owned());
    }
    if !is_prone(&combat.conditions, ruleset, CombatTarget::Player) {
        return Err("the player is not Prone".to_owned());
    }
    if state
        .player_character
        .as_ref()
        .is_none_or(|player| player.hp <= 0)
    {
        return Err("a conscious player character is required to stand".to_owned());
    }
    let speed = player_duel_speed(state, combat, ruleset)?;
    if speed == 0 {
        return Err("the player cannot stand with no movement speed".to_owned());
    }
    let cost = state
        .character
        .as_ref()
        .and_then(|character| {
            ruleset
                .features
                .iter()
                .filter(|feature| character.features.contains(&feature.id))
                .flat_map(|feature| &feature.effects)
                .filter_map(|effect| match effect {
                    crate::AtomicEffect::SetStandingMovementCost(feet) => Some(*feet),
                    _ => None,
                })
                .min()
        })
        .unwrap_or_else(|| speed.div_ceil(2));
    let ordinary_movement_remaining =
        if combat.player_movement_used && combat.player_movement_spent_feet == 0 {
            0
        } else {
            speed.saturating_sub(combat.player_movement_spent_feet)
        };
    let movement_remaining =
        ordinary_movement_remaining.saturating_add(combat.tactical_shift_movement_remaining_feet);
    if movement_remaining < cost {
        return Err("not enough movement remains to stand".to_owned());
    }
    Ok(cost)
}

pub(super) fn within_basic_duel_range(combat: &CombatState, actor: CombatActor) -> bool {
    combat.setup.movement.is_none_or(|movement| {
        combat.setup.opponent.is_some_and(|opponent| {
            opponent.distance_feet
                <= match actor {
                    CombatActor::Player => movement.player_basic_range_feet,
                    CombatActor::Enemy => movement.enemy_attack_range_feet,
                }
        })
    })
}

pub(super) fn within_melee_duel_range(combat: &CombatState) -> bool {
    within_melee_duel_range_at_target(combat, CombatTarget::Enemy)
}

pub(super) fn within_melee_duel_range_at_target(
    combat: &CombatState,
    target: CombatTarget,
) -> bool {
    let distance_feet = match target {
        CombatTarget::Player | CombatTarget::Ally(_) => None,
        CombatTarget::Enemy => combat.setup.opponent.map(|opponent| opponent.distance_feet),
        CombatTarget::AdditionalOpponent(id) => combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .map(|opponent| opponent.targeting.distance_feet),
    };
    combat
        .setup
        .movement
        .is_some_and(crate::combat::DuelMovement::is_valid)
        && distance_feet.is_some_and(|distance| distance <= 5)
}

pub(super) fn equipped_weapon_profile<'a>(
    state: &GameState,
    ruleset_catalog: &'a RulesetCatalog,
) -> Option<&'a crate::WeaponProfile> {
    equipped_weapon_profile_in_slot(state, ruleset_catalog, crate::EquipmentSlot::Weapon)
}

/// Whether the equipped versatile weapon can use its alternate two-handed grip.
///
/// A shield or an offhand weapon occupies the other hand, so the action must be
/// rejected until that equipment is removed.
pub(super) fn versatile_two_handed_attack_allowed(
    state: &GameState,
    catalog: &RulesetCatalog,
) -> bool {
    equipped_weapon_profile(state, catalog)
        .is_some_and(|profile| profile.versatile_damage_dice.is_some())
        && state
            .equipment
            .equipped_in(crate::EquipmentSlot::Shield)
            .is_none()
        && state
            .equipment
            .equipped_in(crate::EquipmentSlot::OffhandWeapon)
            .is_none()
}

pub(super) fn equipped_weapon_profile_in_slot<'a>(
    state: &GameState,
    ruleset_catalog: &'a RulesetCatalog,
    slot: crate::EquipmentSlot,
) -> Option<&'a crate::WeaponProfile> {
    equipped_weapon_item_in_slot(state, ruleset_catalog, slot)
        .and_then(|item| item.weapon_profile.as_ref())
}

pub(super) fn equipped_weapon_item_in_slot<'a>(
    state: &GameState,
    ruleset_catalog: &'a RulesetCatalog,
    slot: crate::EquipmentSlot,
) -> Option<&'a crate::ItemDefinition> {
    let instance_id = state.equipment.equipped_in(slot)?;
    let instance = state.inventory.unique_items().get(&instance_id)?;
    let item = ruleset_catalog
        .items
        .iter()
        .find(|item| item.id == instance.definition_id)?;
    let inventory = item.inventory.as_ref()?;
    (inventory.stack_limit.is_none()
        && inventory.equipment_slot == Some(crate::EquipmentSlot::Weapon))
    .then_some(item)
}

pub(super) fn two_weapon_offhand_profile<'a>(
    state: &GameState,
    catalog: &'a RulesetCatalog,
) -> Option<&'a crate::WeaponProfile> {
    let main_id = state.equipment.equipped_in(crate::EquipmentSlot::Weapon)?;
    let offhand_id = state
        .equipment
        .equipped_in(crate::EquipmentSlot::OffhandWeapon)?;
    let main = equipped_weapon_profile(state, catalog)?;
    let offhand =
        equipped_weapon_profile_in_slot(state, catalog, crate::EquipmentSlot::OffhandWeapon)?;
    (main_id != offhand_id
        && main.light
        && main.normal_range_feet.is_none()
        && offhand.light
        && offhand.normal_range_feet.is_none())
    .then_some(offhand)
}

/// Returns the equipped offhand weapon when its selected Nick mastery moves
/// the Light-property extra attack into the Attack action.
pub(super) fn selected_nick_offhand_weapon<'a>(
    state: &GameState,
    catalog: &'a RulesetCatalog,
) -> Option<&'a crate::ItemDefinition> {
    let item = equipped_weapon_item_in_slot(state, catalog, crate::EquipmentSlot::OffhandWeapon)?;
    let profile = item.weapon_profile.as_ref()?;
    let character = state.character.as_ref()?;
    (profile.mastery == Some(crate::WeaponMasteryProperty::Nick)
        && two_weapon_offhand_profile(state, catalog).is_some()
        && crate::weapon_mastery::character_mastered_weapon(character, catalog, &item.id))
    .then_some(item)
}

pub(super) fn within_weapon_duel_range(
    combat: &CombatState,
    profile: &crate::WeaponProfile,
) -> bool {
    within_weapon_duel_range_at_target(combat, profile, CombatTarget::Enemy)
}

pub(super) fn within_weapon_duel_range_at_target(
    combat: &CombatState,
    profile: &crate::WeaponProfile,
    target: CombatTarget,
) -> bool {
    let distance_feet = match target {
        CombatTarget::Player | CombatTarget::Ally(_) => None,
        CombatTarget::Enemy => combat.setup.opponent.map(|opponent| opponent.distance_feet),
        CombatTarget::AdditionalOpponent(id) => combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .map(|opponent| opponent.targeting.distance_feet),
    };
    combat
        .setup
        .movement
        .is_some_and(crate::combat::DuelMovement::is_valid)
        && distance_feet.is_some_and(|distance| {
            distance
                <= if profile.thrown_range.is_some() {
                    5
                } else {
                    profile.reach_feet
                }
        })
}

/// Emits the terminal event and its authored scene route.
pub(super) fn append_combat_end(
    mut events: Vec<GameEvent>,
    combat: &CombatState,
    outcome: CombatOutcome,
    state: &GameState,
) -> Vec<GameEvent> {
    events.push(GameEvent::CombatEnded {
        outcome,
        setup: Box::new(combat.setup.clone()),
    });
    let target = match outcome {
        CombatOutcome::Victory => combat.setup.victory_target.clone(),
        CombatOutcome::Escaped => combat.setup.escape_target.clone(),
        CombatOutcome::Defeat => combat.setup.defeat_target.clone(),
        CombatOutcome::OpponentEscaped => combat
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .and_then(|tactics| tactics.opponent_escape_target.clone())
            .or_else(|| combat.setup.victory_target.clone()),
    };
    if let Some(to) = target {
        events.push(GameEvent::SceneEntered {
            from: state.active_scene.clone(),
            to,
        });
    }
    events
}
