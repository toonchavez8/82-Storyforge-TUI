//! Thrown-weapon range, replay, and exact-instance recovery regressions.

use super::*;

fn thrown_weapon_engine(distance_feet: u16, seed: u64) -> GameEngine {
    let mut engine = super::weapon_strike_engine(distance_feet, seed, false);
    let item = engine
        .ruleset_catalog
        .items
        .iter_mut()
        .find(|item| item.id.as_str() == "test.item.training-sword")
        .expect("the weapon fixture should have its training sword");
    let profile = item
        .weapon_profile
        .as_mut()
        .expect("the training sword should have a weapon profile");
    profile.thrown_range = Some(crate::ThrownWeaponRange {
        normal_feet: 30,
        long_feet: 120,
    });
    profile.reach_feet = 5;
    engine.state.combat.as_mut().unwrap().enemy_hp = 100;
    engine
}

#[test]
fn thrown_weapon_attack_replays_and_leaves_the_exact_equipped_instance() {
    let mut engine = thrown_weapon_engine(60, 37);
    assert!(engine.duel_weapon_throw_available());
    assert!(!engine.duel_weapon_strike_available());
    let instance_id = engine
        .state
        .equipment
        .equipped_in(crate::EquipmentSlot::Weapon)
        .expect("the fixture should equip its weapon");
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponThrow,
    });
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label == "Weapon strike attack"
                && roll.request.mode == crate::RollMode::Disadvantage
    )));

    let dropped = engine
        .state()
        .combat
        .as_ref()
        .unwrap()
        .dropped_objects
        .last()
        .expect("the thrown weapon should remain on the floor");
    assert_eq!(
        dropped.player_item.as_ref().map(|item| item.instance_id),
        Some(instance_id)
    );
    assert!(
        !engine
            .state()
            .inventory
            .unique_items()
            .contains_key(&instance_id)
    );
    assert_eq!(
        engine
            .state()
            .equipment
            .equipped_in(crate::EquipmentSlot::Weapon),
        None
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponThrown { object } if object == dropped
    )));

    let mut replayed = before;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.inventory, engine.state().inventory);
    assert_eq!(replayed.equipment, engine.state().equipment);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}

#[test]
fn thrown_weapon_recovery_survives_state_save_and_replays_without_spending_a_turn() {
    let mut engine = thrown_weapon_engine(5, 41);
    let instance_id = engine
        .state
        .equipment
        .equipped_in(crate::EquipmentSlot::Weapon)
        .expect("the fixture should equip its weapon");
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponThrow,
    });
    let saved_state = ron::to_string(engine.state()).expect("the thrown state should serialize");
    engine.state = ron::from_str(&saved_state).expect("the thrown state should resume");
    let round_before_pickup = engine.state().combat.as_ref().unwrap().round;
    assert!(engine.duel_thrown_weapon_recovery_available(0));
    let before_pickup = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::RecoverThrownWeapon { object_index: 0 },
    });

    assert_eq!(
        engine
            .state()
            .inventory
            .unique_items()
            .get(&instance_id)
            .map(|item| item.instance_id),
        Some(instance_id)
    );
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .dropped_objects
            .is_empty()
    );
    assert_eq!(
        engine.state().combat.as_ref().unwrap().round,
        round_before_pickup
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatThrownWeaponRecovered {
            object_index: 0,
            ..
        }
    )));

    let mut replayed = before_pickup;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.inventory, engine.state().inventory);
    assert_eq!(replayed.equipment, engine.state().equipment);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}

#[test]
fn thrown_weapon_rejects_targets_past_long_range_without_mutation() {
    let mut engine = thrown_weapon_engine(125, 43);
    assert!(!engine.duel_weapon_throw_available());
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponThrow,
    });

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, before.combat);
    assert_eq!(engine.state().inventory, before.inventory);
    assert_eq!(engine.state().equipment, before.equipment);
    assert_eq!(engine.state().rng_counter, before.rng_counter);
}

#[test]
fn thrown_weapon_can_be_recovered_after_a_lethal_hit() {
    let seed = (0..256)
        .find(|seed| {
            let mut engine = thrown_weapon_engine(5, *seed);
            let combat = engine.state.combat.as_mut().unwrap();
            combat.enemy_hp = 1;
            combat.setup.enemy_ac = 0;
            engine
                .dispatch(GameCommand::CombatAction {
                    action: CombatAction::WeaponThrow,
                })
                .iter()
                .any(|event| {
                    matches!(
                        event,
                        GameEvent::CombatDamageApplied {
                            target: CombatTarget::Enemy,
                            remaining_hp: 0,
                            ..
                        }
                    )
                })
        })
        .expect("a deterministic seed should hit the low-AC target");
    let mut engine = thrown_weapon_engine(5, seed);
    let combat = engine.state.combat.as_mut().unwrap();
    combat.enemy_hp = 1;
    combat.setup.enemy_ac = 0;
    let instance_id = engine
        .state
        .equipment
        .equipped_in(crate::EquipmentSlot::Weapon)
        .expect("the fixture should equip its weapon");
    let before_throw = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponThrow,
    });

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponThrown { object }
            if object.player_item.as_ref().map(|item| item.instance_id) == Some(instance_id)
    )));
    assert_eq!(engine.state().combat.as_ref().unwrap().enemy_hp, 0);
    assert!(engine.duel_thrown_weapon_recovery_available(0));
    let mut replayed = before_throw;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.inventory, engine.state().inventory);
    assert_eq!(replayed.equipment, engine.state().equipment);

    let recovery = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::RecoverThrownWeapon { object_index: 0 },
    });

    assert!(recovery.iter().any(|event| matches!(
        event,
        GameEvent::CombatThrownWeaponRecovered {
            object_index: 0,
            object,
        } if object.player_item.as_ref().map(|item| item.instance_id) == Some(instance_id)
    )));
    assert!(
        engine
            .state()
            .inventory
            .unique_items()
            .contains_key(&instance_id)
    );
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .dropped_objects
            .is_empty()
    );
}
