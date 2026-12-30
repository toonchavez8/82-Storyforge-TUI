//! Verify Second Wind's saved extra movement and deterministic replay.

use super::*;
use crate::{DuelMovement, DuelMovementEnvironment, DuelOpponent};

fn grant_tactical_shift(engine: &mut GameEngine, class: ContentId) {
    let feature = ContentId::new("test.feature.tactical-shift").expect("valid feature ID");
    engine.ruleset_catalog.features.push(FeatureDefinition {
        id: feature.clone(),
        title: "Tactical Shift".to_owned(),
        description: String::new(),
        prerequisites: Vec::new(),
        effects: vec![AtomicEffect::TacticalShift {
            class,
            resource: ContentId::new("test.resource.class-healing").expect("valid resource ID"),
        }],
    });
    engine
        .state
        .character
        .as_mut()
        .expect("a ruleset character exists")
        .features
        .insert(feature);
    let combat = engine.state.combat.as_mut().expect("a duel exists");
    combat.setup.movement = Some(DuelMovement {
        environment: DuelMovementEnvironment::Ground,
        retreat_limit_feet: 60,
        enemy_speed_feet: 0,
        enemy_attack_range_feet: 5,
        player_basic_range_feet: 60,
    });
    combat.setup.opponent = Some(DuelOpponent {
        kind: crate::DuelCreatureKind::Humanoid,
        distance_feet: 5,
        visible: true,
        hostile: true,
        attracted_to_character: false,
        magical_resistance: false,
        size: Some(crate::CreatureSize::Medium),
        on_ground: Some(true),
        wearing_shoes: Some(true),
    });
    combat.enemy_hp = 100;
    combat.setup.enemy_attack_bonus = i8::MIN;
}

#[test]
fn second_wind_after_normal_movement_grants_and_spends_half_speed() {
    let (mut engine, _, feature_index) =
        super::class_healing_engine().expect("the healing fixture is valid");
    let class = engine
        .state
        .character
        .as_ref()
        .expect("the player has a character")
        .classes[0]
        .class_id
        .clone();
    grant_tactical_shift(&mut engine, class);
    let initial = engine.state.clone();

    let first_move = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::MoveAway,
    });
    assert!(matches!(
        first_move.as_slice(),
        [
            GameEvent::CombatActionDeclared {
                action: CombatAction::MoveAway
            },
            GameEvent::CombatMoved {
                previous_distance_feet: 5,
                current_distance_feet: 35,
                movement_spent_feet: Some(30),
                ..
            }
        ]
    ));

    let healing = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::UseClassHealing { feature_index },
    });
    assert!(matches!(
        healing.last(),
        Some(GameEvent::ClassHealingUsed {
            tactical_shift_movement_feet: 15,
            ..
        })
    ));
    let saved_combat = engine
        .state
        .combat
        .as_ref()
        .expect("the duel remains active");
    assert_eq!(saved_combat.tactical_shift_movement_remaining_feet, 15);
    let serialized = ron::ser::to_string(saved_combat).expect("combat state serializes");
    let restored: CombatState = ron::from_str(&serialized).expect("combat state resumes");
    assert_eq!(restored.tactical_shift_movement_remaining_feet, 15);

    let shifted_move = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::MoveAway,
    });
    assert!(matches!(
        shifted_move.as_slice(),
        [
            GameEvent::CombatActionDeclared {
                action: CombatAction::MoveAway
            },
            GameEvent::CombatMoved {
                previous_distance_feet: 35,
                current_distance_feet: 50,
                movement_spent_feet: Some(15),
                ..
            }
        ]
    ));
    let combat = engine
        .state
        .combat
        .as_ref()
        .expect("the duel remains active");
    assert_eq!(combat.player_movement_spent_feet, 45);
    assert_eq!(combat.tactical_shift_movement_remaining_feet, 0);

    let mut replayed = initial;
    for events in [&first_move, &healing, &shifted_move] {
        apply_events_with_magic_rules(
            &mut replayed,
            events,
            &InventoryRules::default(),
            &LootRules::default(),
            &engine.ruleset_catalog,
            &engine.magic_rules,
        );
    }
    assert_eq!(replayed.combat, engine.state.combat);
    assert_eq!(replayed.character, engine.state.character);
    assert_eq!(replayed.player_character, engine.state.player_character);
}

#[test]
fn tactical_shift_is_not_applied_before_fighter_level_five() {
    let (mut engine, _, feature_index) =
        super::class_healing_engine().expect("the healing fixture is valid");
    let class = engine
        .state
        .character
        .as_ref()
        .expect("the player has a character")
        .classes[0]
        .class_id
        .clone();
    grant_tactical_shift(&mut engine, class);
    engine
        .state
        .character
        .as_mut()
        .expect("the player has a character")
        .classes[0]
        .level = 4;

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::UseClassHealing { feature_index },
    });

    assert!(matches!(
        events.last(),
        Some(GameEvent::ClassHealingUsed {
            tactical_shift_movement_feet: 0,
            ..
        })
    ));
    assert_eq!(
        engine
            .state
            .combat
            .as_ref()
            .expect("the duel remains active")
            .tactical_shift_movement_remaining_feet,
        0
    );
}
