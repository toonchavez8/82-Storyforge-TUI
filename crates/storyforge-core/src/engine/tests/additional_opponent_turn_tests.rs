//! Multi-opponent response order, movement, damage, and continuation coverage.

use crate::{
    AllyId, BattlefieldDefinition, CombatAction, CombatState, CombatTarget, DiceGroup, DiceRoll,
    DiceRollRequest, DuelAllyDefinition, DuelCreatureKind, DuelOpponent, DuelOpponentAttack,
    DuelOpponentDefinition, GameCommand, GameEvent, LootRules, OpponentId, PendingEnemyAttack,
    RollMode, apply_events_with_magic_rules,
};
use rand::SeedableRng;

fn opponent(id: u16, position_feet: i32, attack_bonus: i8) -> DuelOpponentDefinition {
    DuelOpponentDefinition {
        id: OpponentId(id),
        name: format!("Practice opponent {id}"),
        hit_points: 12,
        armor_class: 13,
        attack: DuelOpponentAttack {
            attack_bonus,
            damage: DiceRollRequest {
                label: format!("practice opponent {id} damage"),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: 30,
        attack_range_feet: 5,
        position_feet,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Humanoid,
            distance_feet: u16::try_from(position_feet.unsigned_abs()).unwrap(),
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

fn with_opponents(seed: u64) -> crate::GameEngine {
    let mut engine = super::weapon_strike_engine(15, seed, false);
    let mut setup = engine.state().combat.as_ref().unwrap().setup.clone();
    // IDs intentionally differ from roster positions to catch index-based routing.
    setup.additional_opponents = vec![opponent(9, -20, 30), opponent(7, 30, 30)];
    engine.state.combat = Some(CombatState::from_setup(setup));
    engine.state.combat.as_mut().unwrap().bonus_action_used = true;
    engine
}

fn replay(engine: &crate::GameEngine, state: &mut crate::GameState, events: &[GameEvent]) {
    apply_events_with_magic_rules(
        state,
        events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    state.event_log.extend(events.iter().cloned());
}

#[test]
fn direct_weapon_strike_uses_the_selected_stable_target_and_replays() {
    let mut engine = super::weapon_strike_engine(5, 31, false);
    let mut setup = engine.state().combat.as_ref().unwrap().setup.clone();
    setup.enemy_hp = 1_000;
    setup.enemy_ac = 1;
    setup.additional_opponents = vec![opponent(73, -5, 0)];
    setup.additional_opponents[0].hit_points = 1_000;
    setup.additional_opponents[0].armor_class = 1;
    engine.state.combat = Some(CombatState::from_setup(setup));

    let target = CombatTarget::AdditionalOpponent(OpponentId(73));
    assert!(engine.duel_weapon_strike_targets().contains(&target));
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::WeaponStrike,
        target,
    });

    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: crate::CombatActor::Player,
                target: Some(CombatTarget::AdditionalOpponent(OpponentId(73))),
                hit: true,
                ..
            }
        )),
        "{events:#?}"
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatDamageApplied {
                target: CombatTarget::AdditionalOpponent(OpponentId(73)),
                ..
            }
        )),
        "{events:#?}"
    );
    let combat = engine.state().combat.as_ref().unwrap();
    assert_eq!(combat.enemy_hp, 1_000);
    assert!(combat.additional_opponents[0].hit_points < 1_000);

    let mut replayed = before;
    replay(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.player_character, engine.state().player_character);
    let serialized = ron::ser::to_string(&replayed).expect("targeted weapon state should save");
    let restored: crate::GameState =
        ron::from_str(&serialized).expect("targeted weapon state should resume");
    assert_eq!(restored.combat, replayed.combat);
}

#[test]
fn response_moves_and_attacks_each_living_opponent_in_authored_order() {
    let mut engine = with_opponents(211);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    });

    let moved = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::CombatOpponentMoved { opponent, .. } => Some(*opponent),
            _ => None,
        })
        .collect::<Vec<_>>();
    let attacks = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::CombatOpponentAttackResolved { attacker, hit, .. } => {
                Some((*attacker, *hit))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(moved, [OpponentId(9), OpponentId(7)], "{events:?}");
    assert_eq!(attacks, [(OpponentId(9), true), (OpponentId(7), true)]);
    assert!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                GameEvent::CombatDamageApplied {
                    target: CombatTarget::Player,
                    amount,
                    ..
                } if *amount > 0
            ))
            .count()
            >= 2,
        "both added opponents should deal damage: {events:?}"
    );
    assert!(events.contains(&GameEvent::CombatRoundAdvanced { round: 2 }));

    let mut replayed = before;
    replay(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.player_character, engine.state().player_character);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
    let saved = ron::ser::to_string(&replayed).expect("response event log should save");
    let restored: crate::GameState =
        ron::from_str(&saved).expect("response event log should resume");
    assert_eq!(restored.combat, replayed.combat);
    assert_eq!(restored.event_log, replayed.event_log);
}

#[test]
fn primary_opponent_attacks_the_authored_ally_and_saves_the_result() {
    let mut engine = super::weapon_strike_engine(5, 237, false);
    let mut setup = engine.state().combat.as_ref().unwrap().setup.clone();
    setup.enemy_attack_bonus = 100;
    setup.enemy_basic_attack_damage_type = Some(Box::new(
        crate::ContentId::new("core.damage.bludgeoning").unwrap(),
    ));
    setup.enemy_damage = DiceRollRequest {
        label: "primary opponent damage".to_owned(),
        dice: vec![DiceGroup { count: 1, sides: 4 }],
        modifier: 0,
        mode: RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    setup.battlefield = Some(BattlefieldDefinition {
        allies: vec![DuelAllyDefinition {
            id: AllyId(73),
            name: "Courtyard partner".to_owned(),
            hit_points: 8,
            armor_class: 5,
            position_feet: 5,
        }],
        enemy_attack_target: Some(AllyId(73)),
        ..BattlefieldDefinition::default()
    });
    engine.state.combat = Some(CombatState::from_setup(setup));
    engine.state.combat.as_mut().unwrap().bonus_action_used = true;
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    });

    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatAttackResolved {
                attacker: crate::CombatActor::Enemy,
                target: Some(CombatTarget::Ally(AllyId(73))),
                hit: true,
                ..
            }
        )),
        "{events:#?}"
    );
    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatDamageApplied {
                target: CombatTarget::Ally(AllyId(73)),
                amount,
                remaining_hp,
                ..
            } if *amount > 0 && *remaining_hp < 8
        )),
        "{events:#?}"
    );
    assert!(engine.state().combat.as_ref().unwrap().allies[0].hit_points < 8);

    let mut replayed = before;
    replay(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
    let serialized = ron::ser::to_string(engine.state()).expect("combat state should save");
    let restored: crate::GameState =
        ron::from_str(&serialized).expect("combat state should resume");
    assert_eq!(restored.combat, engine.state().combat);
}

#[test]
fn downed_additional_opponents_are_skipped_without_ending_the_duel() {
    let mut engine = with_opponents(223);
    let combat = engine.state.combat.as_mut().unwrap();
    combat
        .additional_opponents
        .iter_mut()
        .find(|opponent| opponent.id == OpponentId(9))
        .unwrap()
        .hit_points = 0;
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    });

    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::CombatOpponentAttackResolved {
            attacker: OpponentId(9),
            ..
        }
    )));
    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatOpponentAttackResolved {
                attacker: OpponentId(7),
                ..
            }
        )),
        "{events:?}"
    );
    assert!(engine.state().combat.as_ref().unwrap().outcome.is_none());

    let mut replayed = before;
    replay(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
}

#[test]
fn replay_rejects_attack_damage_from_unknown_or_downed_opponents() {
    let engine = with_opponents(224);
    let mut downed_state = engine.state().clone();
    downed_state
        .combat
        .as_mut()
        .unwrap()
        .additional_opponents
        .iter_mut()
        .find(|opponent| opponent.id == OpponentId(9))
        .unwrap()
        .hit_points = 0;
    let initial_hp = engine.state().player_character.as_ref().unwrap().hp;

    for attacker in [OpponentId(8), OpponentId(9)] {
        let mut replayed = if attacker == OpponentId(9) {
            downed_state.clone()
        } else {
            engine.state().clone()
        };
        let events = [
            GameEvent::CombatOpponentAttackResolved {
                attacker,
                total: 40,
                target_ac: 10,
                hit: true,
            },
            GameEvent::CombatDamageApplied {
                target: CombatTarget::Player,
                amount: 1,
                remaining_hp: initial_hp - 1,
                concentration_save: None,
                damage_adjustment: None,
            },
        ];

        replay(&engine, &mut replayed, &events);

        assert_eq!(
            replayed.player_character.as_ref().unwrap().hp,
            initial_hp,
            "attacker {attacker:?} should not damage the player"
        );
    }
}

#[test]
fn living_additional_opponents_respond_when_the_primary_opponent_is_downed() {
    let mut engine = with_opponents(225);
    engine.state.combat.as_mut().unwrap().enemy_hp = 0;

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    });

    let attackers = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::CombatOpponentAttackResolved { attacker, .. } => Some(attacker.to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(attackers, [OpponentId(9), OpponentId(7)], "{events:?}");
    assert!(engine.state().combat.as_ref().unwrap().outcome.is_none());
}

#[test]
fn pending_added_opponent_attack_resumes_at_the_next_stable_id() {
    let engine = with_opponents(227);
    let pending = PendingEnemyAttack {
        roll: DiceRoll {
            request: DiceRollRequest {
                label: "practice opponent attack".to_owned(),
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: 30,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: vec![crate::RolledDie {
                sides: 20,
                value: 12,
                kept: true,
            }],
            total: 42,
        },
        target_ac: 12,
        available_spells: vec![crate::ContentId::new("test.reaction").unwrap()],
        attacker_opponent: Some(OpponentId(9)),
    };
    let mut state = engine.state().clone();
    state.combat.as_mut().unwrap().pending_enemy_attack = Some(pending.clone());
    let encoded = ron::ser::to_string(&state).expect("pending attack state should save");
    let restored: crate::GameState =
        ron::from_str(&encoded).expect("pending attack state should resume");
    assert_eq!(
        restored
            .combat
            .as_ref()
            .unwrap()
            .pending_enemy_attack
            .as_ref()
            .unwrap()
            .attacker_opponent,
        Some(OpponentId(9))
    );
    state = restored;
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(229);
    let events = super::super::append_pending_enemy_attack_resolution(
        vec![GameEvent::CombatReactionDeclined],
        &state,
        &pending,
        &engine.ruleset_catalog,
        &mut rng,
    )
    .expect("the pending stable-ID attack should resolve");

    let attackers = events
        .iter()
        .filter_map(|event| match event {
            GameEvent::CombatOpponentAttackResolved { attacker, .. } => Some(attacker.to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(attackers, [OpponentId(9), OpponentId(7)]);
    assert!(events.contains(&GameEvent::CombatRoundAdvanced { round: 2 }));
}

#[test]
fn legacy_pending_attack_without_attacker_identity_still_deserializes() {
    let pending = PendingEnemyAttack {
        roll: DiceRoll {
            request: DiceRollRequest {
                label: "legacy attack".to_owned(),
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier: 2,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: vec![crate::RolledDie {
                sides: 20,
                value: 12,
                kept: true,
            }],
            total: 14,
        },
        target_ac: 12,
        available_spells: Vec::new(),
        attacker_opponent: None,
    };
    let encoded = ron::ser::to_string(&pending).expect("legacy-shaped pending attack saves");
    assert!(!encoded.contains("attacker_opponent"));
    let restored: PendingEnemyAttack =
        ron::from_str(&encoded).expect("legacy pending attack shape should deserialize");
    assert_eq!(restored.attacker_opponent, None);
}
