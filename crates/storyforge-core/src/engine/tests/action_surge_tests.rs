use super::*;
use crate::ActionSurgePhase;

fn action_surge_engine(level: u8, seed: u64) -> (GameEngine, ContentId, u16) {
    let mut engine = super::magical_adrenaline_engine(seed).expect("Fighter fixture should load");
    let class = engine.state.character.as_ref().unwrap().classes[0]
        .class_id
        .clone();
    let resource = ContentId::new("test.resource.action-surge").unwrap();
    let feature = ContentId::new("test.feature.action-surge").unwrap();
    let maximum = RuleFormula::ClassLevelTable(
        class.clone(),
        vec![0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2],
    );
    engine.ruleset_catalog.resources.push(ResourceDefinition {
        id: resource.clone(),
        title: "Action Surge".to_owned(),
        maximum: maximum.clone(),
        recovery: Some("short-or-long-rest".to_owned()),
        short_rest_recovery: None,
    });
    let feature_index = u16::try_from(engine.ruleset_catalog.features.len()).unwrap();
    engine.ruleset_catalog.features.push(FeatureDefinition {
        id: feature.clone(),
        title: "Action Surge".to_owned(),
        description: String::new(),
        prerequisites: Vec::new(),
        effects: vec![
            AtomicEffect::GrantResource {
                resource: resource.clone(),
                maximum,
            },
            AtomicEffect::ActionSurge {
                class,
                resource: resource.clone(),
            },
        ],
    });
    let uses = if level >= 17 { 2 } else { 1 };
    let character = engine.state.character.as_mut().unwrap();
    character.classes[0].level = level;
    character.features.insert(feature);
    character.resources.insert(
        resource.clone(),
        CharacterResource {
            current: uses,
            maximum: uses,
        },
    );
    let mut setup = super::duel_setup();
    setup.enemy_hp = 100;
    setup.enemy_attack_bonus = -5;
    setup.movement = Some(crate::DuelMovement {
        environment: crate::DuelMovementEnvironment::Ground,
        retreat_limit_feet: 60,
        enemy_speed_feet: 30,
        enemy_attack_range_feet: 5,
        player_basic_range_feet: 60,
    });
    setup.opponent = Some(crate::DuelOpponent {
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
    engine.state.combat = Some(CombatState::from_setup(setup));
    (engine, resource, feature_index)
}

fn strike(engine: &mut GameEngine) -> Vec<GameEvent> {
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::UnarmedStrike,
    })
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this regression follows activation through serialization, rejection, resolution, and replay"
)]
fn action_surge_defers_enemy_response_and_replays_the_additional_action() {
    let (mut engine, resource, feature_index) = action_surge_engine(2, 401);
    assert_eq!(
        engine.action_surge_options(),
        vec![(feature_index, "Action Surge")]
    );
    let before = engine.state.clone();

    let used = engine.dispatch(GameCommand::UseActionSurge { feature_index });
    assert!(
        matches!(
            used.as_slice(),
            [GameEvent::ActionSurgeUsed {
                previous_resource: CharacterResource {
                    current: 1,
                    maximum: 1
                },
                current_resource: CharacterResource {
                    current: 0,
                    maximum: 1
                },
                ..
            }]
        ),
        "unexpected activation events: {used:?}"
    );
    assert_eq!(
        engine.state.combat.as_ref().unwrap().action_surge_phase,
        Some(ActionSurgePhase::MainActionRequired)
    );

    let main_action = strike(&mut engine);
    assert!(
        main_action.iter().any(|event| matches!(
            event,
            GameEvent::ActionSurgeAdditionalActionReady { round: 1 }
        )),
        "unexpected main-action events: {main_action:?}"
    );
    assert!(
        !main_action
            .iter()
            .any(|event| matches!(event, GameEvent::CombatRoundAdvanced { .. }))
    );
    assert_eq!(engine.state.combat.as_ref().unwrap().round, 1);
    assert_eq!(
        engine.state.combat.as_ref().unwrap().action_surge_phase,
        Some(ActionSurgePhase::AdditionalActionReady)
    );

    let serialized = ron::ser::to_string(engine.state()).unwrap();
    let resumed: GameState = ron::from_str(&serialized).unwrap();
    assert_eq!(resumed.combat, engine.state.combat);
    assert_eq!(resumed.character, engine.state.character);

    let before_magic = engine.state.clone();
    let rejected = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::CastCantrip,
    });
    assert!(matches!(
        rejected.as_slice(),
        [GameEvent::CommandRejected { reason }] if reason.contains("Magic action")
    ));
    assert_eq!(engine.state.rng_counter, before_magic.rng_counter);
    assert_eq!(engine.state.combat, before_magic.combat);
    assert_eq!(engine.state.character, before_magic.character);

    let additional_action = strike(&mut engine);
    assert!(additional_action.iter().any(|event| matches!(
        event,
        GameEvent::ActionSurgeAdditionalActionResolved {
            round: 1,
            used: true
        }
    )));
    assert!(
        additional_action
            .iter()
            .any(|event| matches!(event, GameEvent::CombatRoundAdvanced { .. }))
    );
    assert_eq!(engine.state.combat.as_ref().unwrap().round, 2);
    assert_eq!(
        engine.state.combat.as_ref().unwrap().action_surge_phase,
        None
    );
    assert_eq!(
        engine.state.character.as_ref().unwrap().resources[&resource].current,
        0
    );

    let all_events = used
        .into_iter()
        .chain(main_action)
        .chain(additional_action)
        .collect::<Vec<_>>();
    let mut replayed = before;
    super::super::apply_events_with_magic_rules(
        &mut replayed,
        &all_events,
        &InventoryRules::default(),
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.character, engine.state.character);
    assert_eq!(replayed.combat, engine.state.combat);

    let legacy_combat = CombatState::from_setup(super::duel_setup());
    let legacy_snapshot = ron::ser::to_string(&legacy_combat).unwrap();
    let legacy_resumed: CombatState = ron::from_str(&legacy_snapshot).unwrap();
    assert_eq!(legacy_resumed.action_surge_phase, None);
    assert_eq!(legacy_resumed.action_surge_used_round, None);
}

#[test]
fn action_surge_allows_one_use_per_turn_and_two_before_a_rest_at_level_seventeen() {
    let (mut engine, resource, feature_index) = action_surge_engine(17, 402);
    assert_eq!(
        engine.state.character.as_ref().unwrap().resources[&resource].maximum,
        2
    );

    for expected_remaining in [1, 0] {
        let used = engine.dispatch(GameCommand::UseActionSurge { feature_index });
        assert!(
            matches!(used.first(), Some(GameEvent::ActionSurgeUsed { .. })),
            "unexpected activation events: {used:?}"
        );
        assert_eq!(
            engine.state.character.as_ref().unwrap().resources[&resource].current,
            expected_remaining
        );
        let _ = strike(&mut engine);
        let _ = strike(&mut engine);
    }
    assert!(engine.action_surge_options().is_empty());

    let (mut engine, resource, feature_index) = action_surge_engine(17, 403);
    let used = engine.dispatch(GameCommand::UseActionSurge { feature_index });
    assert!(
        matches!(used.first(), Some(GameEvent::ActionSurgeUsed { .. })),
        "unexpected activation events: {used:?}"
    );
    let repeated = engine.dispatch(GameCommand::UseActionSurge { feature_index });
    assert!(matches!(
        repeated.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(
        engine.state.character.as_ref().unwrap().resources[&resource].current,
        1
    );
}

#[test]
fn action_surge_can_be_declined_and_short_rest_restores_all_uses() {
    let (mut engine, resource, feature_index) = action_surge_engine(17, 404);
    engine.dispatch(GameCommand::UseActionSurge { feature_index });
    let declined = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    });
    assert!(
        declined
            .iter()
            .any(|event| matches!(event, GameEvent::ActionSurgeMainActionDeclined { round: 1 })),
        "unexpected End Turn events: {declined:?}"
    );
    assert_eq!(
        engine.state.combat.as_ref().unwrap().action_surge_phase,
        None
    );
    assert_eq!(
        engine.state.character.as_ref().unwrap().resources[&resource].current,
        1
    );

    engine.state.combat = None;
    engine.state.world = Some(WorldState::new(
        ContentId::new("test.location.rest").unwrap(),
        true,
        Vec::new(),
    ));
    let rested = engine.dispatch(GameCommand::ShortRest);
    assert!(
        rested
            .iter()
            .any(|event| matches!(event, GameEvent::ShortRested { .. }))
    );
    assert_eq!(
        engine.state.character.as_ref().unwrap().resources[&resource].current,
        2
    );
}
