//! Early-ending and replay coverage for social Veela Charm in a duel.

use crate::{
    ActorDefinition, ActorState, AttitudeBand, AttitudeProfile, AttitudeThreshold, AttitudeWeight,
    CombatAction, CombatState, CompanionAction, CompanionCommand, CompanionEvent, CompanionTurn,
    ContentId, DiceRoll, DiceRollRequest, GameCommand, GameEngine, GameEvent, GameState,
    RelationshipAxis, RelationshipEvent, RelationshipRules, RollMode, RulesetCatalog, SocialRules,
    SpellEffectApplication, TargetedSpellCast, VeelaCharmHarmSource, VeelaCharmRecord,
    VeelaCharmTarget, WorldState,
};

fn id(value: &str) -> ContentId {
    ContentId::new(value).expect("test ID should be valid")
}

fn actor_and_rules() -> (ContentId, RelationshipRules) {
    let actor = id("test.actor.charmed-duelist");
    let definition = ActorDefinition {
        id: actor.clone(),
        name: "Iren".to_owned(),
        pronouns: "they/them".to_owned(),
        relationship: [(RelationshipAxis::Trust, 0)].into(),
        attitude: AttitudeProfile {
            weights: vec![AttitudeWeight {
                axis: RelationshipAxis::Trust,
                weight: 1,
            }],
            thresholds: vec![
                AttitudeThreshold {
                    minimum: -5,
                    band: AttitudeBand::Hostile,
                },
                AttitudeThreshold {
                    minimum: 0,
                    band: AttitudeBand::Neutral,
                },
                AttitudeThreshold {
                    minimum: 4,
                    band: AttitudeBand::Warm,
                },
            ],
        },
    };
    let rules = RelationshipRules::new(vec![definition], Vec::new(), Vec::new())
        .expect("relationship actor should be valid")
        .with_veela_charm_targets(vec![VeelaCharmTarget {
            actor: actor.clone(),
            wisdom_save_modifier: 0,
        }])
        .expect("charm target should be valid");
    (actor, rules)
}

fn charmed_state(actor: &ContentId) -> GameState {
    let mut state = GameState::new(id("test.scene.relationship-duel"));
    state.world = Some(WorldState::new(id("test.location.duel"), true, Vec::new()));
    state.relationships.actors.insert(
        actor.clone(),
        ActorState {
            relationship: [(RelationshipAxis::Trust, 0)].into(),
            veela_charms: vec![VeelaCharmRecord {
                feature: id("ww.feature.veela-charm"),
                condition: id("ww.condition.veela-charmed"),
                applied_at_minute: 0,
                expires_at_minute: 60,
                ended_at_minute: None,
            }],
            ..ActorState::default()
        },
    );
    state.character = Some(crate::CharacterAggregate::new(
        id("test.ruleset"),
        "test-fingerprint".to_owned(),
    ));
    state.player_character = Some(super::combat_character(30, 0));
    state
}

fn linked_setup(actor: &ContentId) -> crate::DuelSetup {
    let mut setup = super::duel_setup();
    setup.enemy_hp = 50;
    setup.enemy_ac = 1;
    setup.enemy_relationship_actor = Some(actor.clone());
    setup.movement = Some(crate::DuelMovement {
        environment: crate::DuelMovementEnvironment::Ground,
        retreat_limit_feet: 60,
        enemy_speed_feet: 0,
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
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });
    setup
}

fn nested_spell_damage_event() -> GameEvent {
    let roll = DiceRoll {
        request: DiceRollRequest {
            label: "Iren takes one force damage".to_owned(),
            dice: Vec::new(),
            modifier: 1,
            mode: RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
        dice: Vec::new(),
        total: 1,
    };
    GameEvent::TargetedSpellCast(Box::new(TargetedSpellCast {
        target: crate::CombatTarget::Enemy,
        additional_targets: Vec::new(),
        area_center_feet_from_player: None,
        condition_to_remove: None,
        held_object_target: None,
        object_drop_direction: None,
        magic_events: Vec::new(),
        applications: vec![SpellEffectApplication::RangedSpellAttack {
            roll: roll.clone(),
            target_ac: 10,
            hit: true,
            on_hit: vec![SpellEffectApplication::Damage {
                target: crate::CombatTarget::Enemy,
                damage_type: id("core.damage.force"),
                roll,
                bonus_dice: Vec::new(),
                damage_multiplier: 1,
                half_damage: false,
                damage_resisted: false,
                damage_vulnerable: false,
                damage_immune: false,
                previous_hit_points: 50,
                current_hit_points: 49,
                concentration_save: None,
            }],
            on_miss: Vec::new(),
        }],
    }))
}

#[test]
fn player_damage_ends_linked_social_charm_and_replays_the_transition() {
    let (actor, relationships) = actor_and_rules();
    let mut engine =
        GameEngine::new(charmed_state(&actor), 814).with_relationship_rules(relationships.clone());
    engine.dispatch(GameCommand::StartDuel {
        setup: Box::new(linked_setup(&actor)),
    });
    let before_harm = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::UnarmedStrike,
    });
    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::Relationship(event)
                if matches!(
                    event.as_ref(),
                    RelationshipEvent::VeelaCharmEndedByHarm {
                        actor: ended_actor,
                        source: VeelaCharmHarmSource::Player,
                        ..
                    } if ended_actor == &actor
                )
        )),
        "player damage should end the linked charm: {events:#?}"
    );
    assert_eq!(
        engine.state().relationships.actors[&actor].veela_charms[0].ended_at_minute,
        Some(0)
    );
    assert!(
        engine
            .relationship_rules()
            .actor_knows_veela_charm(engine.state(), &actor)
    );
    assert_eq!(
        engine
            .relationship_rules()
            .veela_charm_minutes_remaining(engine.state(), &actor),
        None
    );

    let social = SocialRules {
        relationships,
        ..SocialRules::default()
    };
    let mut replayed = before_harm.clone();
    crate::apply_events_with_social_rules(
        &mut replayed,
        &events,
        &crate::InventoryRules::default(),
        &crate::LootRules::default(),
        &RulesetCatalog::default(),
        &crate::MagicRules::default(),
        &crate::CraftingRules::default(),
        None,
        &crate::QuestRules::default(),
        &social,
    );
    assert_eq!(
        replayed.relationships.actors[&actor].veela_charms,
        engine.state().relationships.actors[&actor].veela_charms
    );

    let mut forged = events;
    let harm = forged
        .iter_mut()
        .find_map(|event| match event {
            GameEvent::Relationship(event) => Some(event),
            _ => None,
        })
        .expect("harm event should be present");
    let RelationshipEvent::VeelaCharmEndedByHarm { current_charms, .. } = harm.as_mut() else {
        panic!("social harm should end Veela Charm");
    };
    current_charms[0].ended_at_minute = Some(1);
    let mut forged_replay = before_harm;
    crate::apply_events_with_social_rules(
        &mut forged_replay,
        &forged,
        &crate::InventoryRules::default(),
        &crate::LootRules::default(),
        &RulesetCatalog::default(),
        &crate::MagicRules::default(),
        &crate::CraftingRules::default(),
        None,
        &crate::QuestRules::default(),
        &social,
    );
    assert_eq!(
        forged_replay.relationships.actors[&actor].veela_charms[0].ended_at_minute, None,
        "replay must reject a forged early-end timestamp"
    );
}

#[test]
fn companion_damage_ends_linked_social_charm() {
    let (actor, relationships) = actor_and_rules();
    let mut state = charmed_state(&actor);
    state.combat = Some(CombatState::from_setup(linked_setup(&actor)));
    let companion = id("test.companion.guard");
    let turn = CompanionTurn {
        command: Box::new(CompanionCommand::ActDirect {
            actor: companion.clone(),
            action: CompanionAction::Strike,
        }),
        actor: companion.clone(),
        action: CompanionAction::Strike,
        attack: None,
        target_ac: None,
        effect: None,
        previous_hp: 10,
        current_hp: 7,
        spent_slot: None,
        movement: None,
    };
    let mut events = vec![GameEvent::Companion(Box::new(
        CompanionEvent::TurnResolved(Box::new(turn)),
    ))];

    super::super::social_events::append_social_harm_events(&state, &mut events);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::Relationship(event)
            if matches!(
                event.as_ref(),
                RelationshipEvent::VeelaCharmEndedByHarm {
                    source: VeelaCharmHarmSource::Companion(attacker),
                    ..
                } if attacker == &companion
            )
    )));
    let relationship_event = events
        .iter()
        .find_map(|event| match event {
            GameEvent::Relationship(event) => Some(event.as_ref()),
            _ => None,
        })
        .expect("companion harm should emit a relationship transition");
    assert!(crate::engine::replay::social_harm::apply_veela_charm_harm(
        &mut state,
        &events[..events.len() - 1],
        relationship_event,
        &relationships,
    ));
    assert_eq!(
        state.relationships.actors[&actor].veela_charms[0].ended_at_minute,
        Some(0)
    );
}

#[test]
fn nested_spell_damage_ends_linked_social_charm() {
    let (actor, _) = actor_and_rules();
    let mut state = charmed_state(&actor);
    state.combat = Some(CombatState::from_setup(linked_setup(&actor)));
    let mut events = vec![nested_spell_damage_event()];

    super::super::social_events::append_social_harm_events(&state, &mut events);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::Relationship(event)
            if matches!(
                event.as_ref(),
                RelationshipEvent::VeelaCharmEndedByHarm {
                    source: VeelaCharmHarmSource::Player,
                    ..
                }
            )
    )));
}
