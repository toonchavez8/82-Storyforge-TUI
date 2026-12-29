//! Stable-ID movement and target-distance replay for additional opponents.

use crate::{
    BattlefieldActor, CombatAction, CombatState, DiceGroup, DiceRollRequest, DuelCreatureKind,
    DuelOpponent, DuelOpponentAttack, DuelOpponentDefinition, GameCommand, GameEvent, GameState,
    LootRules, OpponentId, RollMode, apply_events_with_magic_rules,
};

fn practice_opponent(
    id: OpponentId,
    position_feet: i32,
    speed_feet: u16,
) -> DuelOpponentDefinition {
    let distance_feet = u16::try_from(position_feet.unsigned_abs())
        .expect("the test position should fit the authored distance field");
    DuelOpponentDefinition {
        id,
        name: format!("Practice opponent {}", id.0),
        hit_points: 12,
        armor_class: 13,
        attack: DuelOpponentAttack {
            attack_bonus: 3,
            damage: DiceRollRequest {
                label: "practice opponent damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 1,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: speed_feet,
        attack_range_feet: 5,
        position_feet,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Humanoid,
            distance_feet,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: Some(crate::CreatureSize::Medium),
            on_ground: Some(true),
            wearing_shoes: None,
        },
        saving_throw_modifiers: std::collections::BTreeMap::new(),
        identical_to: None,
    }
}

fn engine_with_additional_opponent() -> crate::GameEngine {
    let mut engine = super::weapon_strike_engine(15, 42, false);
    let mut setup = engine
        .state
        .combat
        .as_ref()
        .expect("weapon fixture should start in combat")
        .setup
        .clone();
    setup.additional_opponents = vec![
        practice_opponent(OpponentId(9), -20, 30),
        practice_opponent(OpponentId(7), 30, 30),
    ];
    engine.state.combat = Some(CombatState::from_setup(setup));
    engine
}

fn replay(engine: &crate::GameEngine, state: &mut GameState, events: &[GameEvent]) {
    apply_events_with_magic_rules(
        state,
        events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
}

#[test]
fn additional_opponent_move_replays_by_stable_id_and_updates_target_distance() {
    let engine = engine_with_additional_opponent();
    let before = engine.state.clone();
    let mut replayed = before.clone();
    let events = [GameEvent::CombatOpponentMoved {
        opponent: OpponentId(7),
        previous_position_feet: 30,
        current_position_feet: 20,
    }];

    replay(&engine, &mut replayed, &events);
    replayed.event_log.extend(events.iter().cloned());

    let combat = replayed
        .combat
        .as_ref()
        .expect("combat should remain active");
    assert_eq!(combat.enemy_hp, before.combat.as_ref().unwrap().enemy_hp);
    assert_eq!(
        combat
            .battlefield
            .as_ref()
            .unwrap()
            .positions
            .get(&BattlefieldActor::AdditionalOpponent(OpponentId(7))),
        Some(&20)
    );
    let moved_opponent = combat
        .setup
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == OpponentId(7))
        .expect("the stable opponent ID should remain in the authored roster");
    assert_eq!(moved_opponent.targeting.distance_feet, 20);
    assert_eq!(
        combat
            .battlefield
            .as_ref()
            .unwrap()
            .positions
            .get(&BattlefieldActor::AdditionalOpponent(OpponentId(9))),
        Some(&-20)
    );
    assert_eq!(
        combat.setup.opponent,
        before.combat.as_ref().unwrap().setup.opponent
    );
    let saved = ron::to_string(&replayed).expect("moved combat should save");
    let restored: GameState = ron::from_str(&saved).expect("moved combat should resume");
    assert_eq!(restored.combat, replayed.combat);
    assert_eq!(restored.event_log, replayed.event_log);
}

#[test]
fn additional_opponent_move_round_trips_with_its_stable_id() {
    let event = GameEvent::CombatOpponentMoved {
        opponent: OpponentId(7),
        previous_position_feet: 30,
        current_position_feet: 20,
    };

    let encoded = ron::to_string(&event).expect("movement event should serialize");
    let decoded: GameEvent = ron::from_str(&encoded).expect("movement event should deserialize");

    assert_eq!(decoded, event);
}

#[test]
fn forged_additional_opponent_moves_do_not_change_the_battlefield() {
    let engine = engine_with_additional_opponent();
    let before = engine.state.clone();
    let invalid_events = [
        GameEvent::CombatOpponentMoved {
            opponent: OpponentId(8),
            previous_position_feet: 30,
            current_position_feet: 20,
        },
        GameEvent::CombatOpponentMoved {
            opponent: OpponentId(7),
            previous_position_feet: 29,
            current_position_feet: 20,
        },
        GameEvent::CombatOpponentMoved {
            opponent: OpponentId(7),
            previous_position_feet: 30,
            current_position_feet: 100,
        },
        GameEvent::CombatOpponentMoved {
            opponent: OpponentId(7),
            previous_position_feet: 30,
            current_position_feet: 20,
        },
    ];

    for (index, event) in invalid_events.iter().enumerate() {
        let mut replayed = before.clone();
        if index == 3 {
            replayed
                .combat
                .as_mut()
                .unwrap()
                .additional_opponents
                .iter_mut()
                .find(|opponent| opponent.id == OpponentId(7))
                .unwrap()
                .hit_points = 0;
        }
        let prior_combat = replayed.combat.clone();

        replay(&engine, &mut replayed, std::slice::from_ref(event));

        assert_eq!(replayed.combat, prior_combat, "invalid move {index}");
    }
}

#[test]
fn legacy_player_movement_refreshes_additional_opponent_distance() {
    let mut engine = super::duel_movement_engine(15, 0);
    let combat = engine.state.combat.as_mut().unwrap();
    let mut setup = combat.setup.clone();
    setup.additional_opponents = vec![
        practice_opponent(OpponentId(9), -20, 30),
        practice_opponent(OpponentId(7), 30, 30),
    ];
    engine.state.combat = Some(CombatState::from_setup(setup));

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::MoveCloser,
    });

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatMoved {
            actor: crate::CombatActor::Player,
            ..
        }
    )));
    let combat = engine.state.combat.as_ref().unwrap();
    let player_position = combat
        .battlefield
        .as_ref()
        .unwrap()
        .positions
        .get(&BattlefieldActor::Player)
        .copied()
        .unwrap();
    let opponent_position = combat
        .battlefield
        .as_ref()
        .unwrap()
        .positions
        .get(&BattlefieldActor::AdditionalOpponent(OpponentId(7)))
        .copied()
        .unwrap();
    assert_eq!(
        combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == OpponentId(7))
            .unwrap()
            .targeting
            .distance_feet,
        u16::try_from(player_position.abs_diff(opponent_position)).unwrap()
    );
}
