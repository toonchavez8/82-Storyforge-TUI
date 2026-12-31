//! Foresight targeting and replay for stable-ID additional opponents.

use super::{assert_forged_foresight_spell_rejected, install_foresight_duel, level_up_fixture};
use crate::{
    CombatCondition, CombatState, CombatTarget, ConditionDefinition, ConditionMovementTrigger,
    ContentId, DiceGroup, DuelCreatureKind, DuelOpponent, DuelOpponentAttack,
    DuelOpponentDefinition, GameCommand, GameEngine, GameEvent, GameState, InventoryRules,
    LootRules, MagicRules, OpponentId, RollMode, RulesetCatalog, SpellDelayedDamage, SpellEffect,
    SpellEffectApplication, apply_events_with_magic_rules,
};

#[test]
fn foresight_replaces_a_visible_additional_opponents_spell_save_and_replays() {
    let (mut engine, ruleset, magic, opponent_id, spell_id) = additional_opponent_save_engine();
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CastSpellAtTargetWithForesight {
        spell: spell_id,
        slot_level: Some(1),
        character_level: 1,
        target: CombatTarget::AdditionalOpponent(opponent_id),
        roll_index: 0,
    });

    let cast = events
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast) => Some(cast),
            _ => None,
        })
        .expect("the targeted spell should resolve");
    assert_eq!(cast.target, CombatTarget::AdditionalOpponent(opponent_id));
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::SavingThrow {
            roll,
            success: true,
            ..
        }] if roll.dice[0].value == 20
    ));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::ForesightSpellRollUsed { index: 0, roll } if roll.dice[0].value == 20
    )));
    assert_eq!(engine.state().foresight_rolls, [3]);

    let mut replay = before.clone();
    apply_events_with_magic_rules(
        &mut replay,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &ruleset,
        &magic,
    );
    assert_eq!(replay.combat, engine.state().combat);
    assert_eq!(replay.character, engine.state().character);
    assert_eq!(replay.foresight_rolls, engine.state().foresight_rolls);
    assert_eq!(replay.rng_counter, engine.state().rng_counter);
    assert_forged_foresight_spell_rejected(&before, events, &ruleset, &magic);
}

#[test]
fn foresight_pauses_before_an_added_opponent_attack_and_is_used_once_per_round() {
    let (mut engine, ruleset, magic, attackers) = additional_opponent_attack_engine(true, true);
    let before = engine.state().clone();
    let offered = engine.dispatch(GameCommand::CombatAction {
        action: crate::CombatAction::EndTurn,
    });
    let paused = engine.state().clone();

    assert_additional_attack_foresight_paused(&offered, &paused, attackers[0]);
    assert_invalid_additional_attack_roll_is_inert(&mut engine, &paused);

    let used = engine.dispatch(GameCommand::UseAdditionalOpponentAttackForesight { roll_index: 0 });
    assert_additional_attack_foresight_used(&used, engine.state(), &attackers);
    assert_additional_attack_foresight_replays(
        before,
        &offered,
        &used,
        &paused,
        engine.state(),
        &ruleset,
        &magic,
    );
}

fn assert_additional_attack_foresight_paused(
    offered: &[GameEvent],
    paused: &GameState,
    first_attacker: OpponentId,
) {
    assert!(
        offered.iter().any(|event| matches!(
            event,
            GameEvent::CombatAdditionalOpponentForesightOffered { pending }
                if pending.attacker == first_attacker
        )),
        "the additional opponent should pause before rolling: {offered:#?}"
    );
    assert!(!offered.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.label == "Second training shade attack"
    )));
    assert_eq!(
        paused.combat_reaction_prompt().map(|prompt| prompt.trigger),
        Some(crate::CombatReactionTrigger::AdditionalOpponentPreRoll)
    );
}

fn assert_invalid_additional_attack_roll_is_inert(engine: &mut GameEngine, paused: &GameState) {
    let rejected = engine.dispatch(GameCommand::UseAdditionalOpponentAttackForesight {
        roll_index: usize::MAX,
    });
    assert!(matches!(
        rejected.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, paused.combat);
    assert_eq!(engine.state().foresight_rolls, paused.foresight_rolls);
    assert_eq!(engine.state().rng_counter, paused.rng_counter);
}

fn assert_additional_attack_foresight_used(
    used: &[GameEvent],
    state: &GameState,
    attackers: &[OpponentId],
) {
    assert!(
        used.iter().any(|event| matches!(
            event,
            GameEvent::ForesightCombatRollUsed { index: 0, roll }
                if roll.request.label == "Second training shade attack" && roll.dice[0].value == 20
        )),
        "Foresight condition save did not resolve: {used:#?}"
    );
    assert_eq!(state.foresight_rolls, [3]);
    assert!(state.combat.as_ref().is_some_and(|combat| {
        combat.foresight_used_round == Some(combat.round.saturating_sub(1))
            && combat.pending_additional_opponent_foresight.is_none()
    }));
    assert_eq!(
        used.iter()
            .filter(|event| matches!(
                event,
                GameEvent::CombatAdditionalOpponentForesightOffered { .. }
            ))
            .count(),
        0,
        "a second added opponent cannot open another Foresight prompt in the same round"
    );
    for attacker in attackers {
        assert!(used.iter().any(|event| matches!(
            event,
            GameEvent::CombatOpponentAttackResolved { attacker: resolved, .. }
                if resolved == attacker
        )));
    }
}

fn assert_additional_attack_foresight_replays(
    mut replay: GameState,
    offered: &[GameEvent],
    used: &[GameEvent],
    paused: &GameState,
    expected: &GameState,
    ruleset: &RulesetCatalog,
    magic: &MagicRules,
) {
    apply_events_with_magic_rules(
        &mut replay,
        offered,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        magic,
    );
    assert_eq!(replay.combat, paused.combat);
    apply_events_with_magic_rules(
        &mut replay,
        used,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        magic,
    );
    assert_eq!(replay.combat, expected.combat);
    assert_eq!(replay.foresight_rolls, expected.foresight_rolls);
    assert_eq!(replay.rng_counter, expected.rng_counter);

    let mut forged = used.to_vec();
    let Some(GameEvent::ForesightCombatRollUsed { roll, .. }) = forged
        .iter_mut()
        .find(|event| matches!(event, GameEvent::ForesightCombatRollUsed { .. }))
    else {
        unreachable!()
    };
    roll.dice[0].value = 10;
    roll.total = 10_i16.saturating_add(roll.request.modifier);
    let mut rejected = paused.clone();
    apply_events_with_magic_rules(
        &mut rejected,
        &forged,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        magic,
    );
    assert_eq!(
        &rejected, paused,
        "altered Foresight replay must not advance"
    );
}

#[test]
fn hidden_additional_opponent_does_not_offer_attack_foresight() {
    let (mut engine, _, _, attackers) = additional_opponent_attack_engine(false, false);
    let events = engine.dispatch(GameCommand::CombatAction {
        action: crate::CombatAction::EndTurn,
    });

    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentForesightOffered { .. }
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.label == "Second training shade attack"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatOpponentAttackResolved { attacker, .. }
            if *attacker == attackers[0]
    )));
}

#[test]
fn foresight_pauses_an_added_opponents_action_condition_save_and_resumes() {
    let (mut engine, ruleset, magic, attacker) = additional_opponent_condition_save_engine();
    let before = engine.state().clone();
    let offered = engine.dispatch(GameCommand::CombatAction {
        action: crate::CombatAction::EndTurn,
    });
    let paused = engine.state().clone();
    assert!(
        offered.iter().any(|event| matches!(
            event,
            GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
                if pending.attacker == attacker
                    && pending.condition == ContentId::new("test.condition.immobilized").unwrap()
                    && pending.timing == crate::ConditionSaveTiming::SpendAction
                    && pending.penalty_condition.as_ref().is_some_and(|condition| {
                        condition.as_str() == "test.condition.immobilized"
                    })
                    && pending.penalty_roll.is_some()
        )),
        "condition-save prompt was not offered: {offered:#?}"
    );
    assert!(!offered.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label == "Immobilized: core.ability.wisdom save by spending an action"
    )));
    assert!(paused.combat.as_ref().is_some_and(|combat| {
        combat
            .pending_additional_opponent_condition_foresight
            .as_ref()
            .is_some_and(|pending| pending.attacker == attacker)
    }));

    let invalid = engine.dispatch(GameCommand::UseAdditionalOpponentConditionSaveForesight {
        roll_index: usize::MAX,
    });
    assert!(matches!(
        invalid.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, paused.combat);
    assert_eq!(engine.state().foresight_rolls, paused.foresight_rolls);
    assert_eq!(engine.state().rng_counter, paused.rng_counter);

    let used =
        engine.dispatch(GameCommand::UseAdditionalOpponentConditionSaveForesight { roll_index: 0 });
    let pending_penalty_roll = paused
        .combat
        .as_ref()
        .and_then(|combat| {
            combat
                .pending_additional_opponent_condition_foresight
                .as_ref()
        })
        .and_then(|pending| pending.penalty_roll.clone())
        .expect("the pending save should retain its rolled penalty");
    assert!(
        used.iter().any(|event| matches!(
            event,
            GameEvent::ForesightCombatRollUsed { index: 0, roll }
            if roll.request.label == "Immobilized: core.ability.wisdom save by spending an action"
                    && roll.dice[0].value == 20
        )),
        "Foresight condition save did not resolve: {used:#?}"
    );
    assert!(used.iter().any(|event| matches!(
        event,
        GameEvent::CombatConditionSaveResolved {
            target: CombatTarget::AdditionalOpponent(target),
            penalty_roll: Some(penalty_roll),
            ..
        } if *target == attacker && penalty_roll.as_ref() == pending_penalty_roll.as_ref()
    )));
    assert!(used.iter().any(|event| matches!(
        event,
        GameEvent::CombatConditionSaveResolved {
            target: CombatTarget::AdditionalOpponent(target),
            condition,
            success: true,
            ..
        } if *target == attacker && condition.as_str() == "test.condition.immobilized"
    )));
    assert_eq!(engine.state().foresight_rolls, [3]);
    assert!(engine.state().combat.as_ref().is_some_and(|combat| {
        combat
            .pending_additional_opponent_condition_foresight
            .is_none()
            && combat.foresight_used_round == Some(combat.round.saturating_sub(1))
            && !combat.conditions.iter().any(|condition| {
                condition.target == CombatTarget::AdditionalOpponent(attacker)
                    && condition.condition.as_str() == "test.condition.immobilized"
            })
    }));

    assert_condition_save_events_replay(
        &before,
        &offered,
        Some(&paused),
        &used,
        engine.state(),
        &ruleset,
        &magic,
    );
}

#[test]
fn foresight_pauses_added_opponent_start_and_end_condition_saves() {
    for timing in [
        crate::ConditionSaveTiming::StartOfTurn,
        crate::ConditionSaveTiming::EndOfTurn,
    ] {
        let (mut engine, ruleset, magic, attacker) =
            additional_opponent_condition_save_engine_with_timing(timing);
        let before = engine.state().clone();
        let offered = engine.dispatch(GameCommand::CombatAction {
            action: crate::CombatAction::EndTurn,
        });
        assert!(offered.iter().any(|event| matches!(
            event,
            GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
                if pending.attacker == attacker && pending.timing == timing
        )));
        assert!(
            !offered
                .iter()
                .any(|event| matches!(event, GameEvent::CombatConditionSaveResolved { .. }))
        );
        let paused = engine.state().clone();

        let used = engine
            .dispatch(GameCommand::UseAdditionalOpponentConditionSaveForesight { roll_index: 0 });
        assert!(used.iter().any(|event| matches!(
            event,
            GameEvent::CombatConditionSaveResolved {
                target: CombatTarget::AdditionalOpponent(target),
                timing: resolved_timing,
                success: true,
                ..
            } if *target == attacker && *resolved_timing == timing
        )));
        assert_eq!(engine.state().foresight_rolls, [3]);
        assert!(engine.state().combat.as_ref().is_some_and(|combat| {
            combat
                .pending_additional_opponent_condition_foresight
                .is_none()
                && combat.foresight_used_round == Some(combat.round.saturating_sub(1))
                && !combat.conditions.iter().any(|condition| {
                    condition.target == CombatTarget::AdditionalOpponent(attacker)
                        && condition.condition.as_str() == "test.condition.immobilized"
                })
        }));

        assert_condition_save_events_replay(
            &before,
            &offered,
            Some(&paused),
            &used,
            engine.state(),
            &ruleset,
            &magic,
        );
    }
}

#[test]
fn movement_condition_foresight_resumes_remaining_saves_after_save_reload() {
    let (mut engine, ruleset, magic, attacker) = additional_opponent_movement_save_engine(true, 0);
    let before = engine.state().clone();
    let offered = engine.dispatch(GameCommand::CombatAction {
        action: crate::CombatAction::EndTurn,
    });
    let paused = engine.state().clone();
    assert_movement_foresight_prompt(&offered, &paused, attacker);

    let saved = ron::ser::to_string(&paused).expect("the pending movement save should serialize");
    let restored: GameState = ron::from_str(&saved).expect("the movement prompt should resume");
    assert_eq!(
        restored
            .combat
            .as_ref()
            .unwrap()
            .pending_additional_opponent_condition_foresight,
        paused
            .combat
            .as_ref()
            .unwrap()
            .pending_additional_opponent_condition_foresight
    );
    let mut resumed = GameEngine::new_with_magic_rules(
        restored,
        42,
        engine.inventory_rules.clone(),
        ruleset.clone(),
        LootRules::default(),
        magic.clone(),
    );
    let used = resumed
        .dispatch(GameCommand::UseAdditionalOpponentConditionSaveForesight { roll_index: 0 });
    assert_movement_foresight_resume(&used, &resumed, attacker);

    assert_condition_save_events_replay(
        &before,
        &offered,
        Some(&paused),
        &used,
        resumed.state(),
        &ruleset,
        &magic,
    );
}

fn assert_movement_foresight_prompt(
    events: &[GameEvent],
    paused: &GameState,
    attacker: OpponentId,
) {
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, GameEvent::CombatOpponentMoved { opponent, .. } if *opponent == attacker))
            .count(),
        1,
        "the opponent should move once before the prompt"
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::CombatConditionMovementSaveResolved {
            target: CombatTarget::AdditionalOpponent(target),
            ..
        } if *target == attacker
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
            if pending.attacker == attacker
                && pending.movement_trigger.is_some()
                && pending.condition_index == 0
    )));
    assert_eq!(
        paused
            .combat
            .as_ref()
            .unwrap()
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == attacker)
            .unwrap()
            .targeting
            .distance_feet,
        15
    );
}

fn assert_movement_foresight_resume(
    events: &[GameEvent],
    resumed: &GameEngine,
    attacker: OpponentId,
) {
    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::ForesightCombatRollUsed { index: 0, roll }
                if roll.request.label == "First movement ward: core.ability.dexterity movement save"
                    && roll.dice[0].value == 20
        )),
        "stored movement save did not resolve: {events:#?}"
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                GameEvent::CombatConditionMovementSaveResolved {
                    target: CombatTarget::AdditionalOpponent(target),
                    ..
                } if *target == attacker
            ))
            .count(),
        2,
        "the remaining movement trigger should resolve after the selected save"
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::CombatOpponentMoved { opponent, .. } if *opponent == attacker
    )));
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { .. }
    )));
    assert_eq!(resumed.state().foresight_rolls, [3]);
    assert_eq!(
        resumed
            .state()
            .combat
            .as_ref()
            .unwrap()
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == attacker)
            .unwrap()
            .targeting
            .distance_feet,
        15
    );
    assert!(resumed.state().combat.as_ref().is_some_and(|combat| {
        combat
            .pending_additional_opponent_condition_foresight
            .is_none()
            && combat.foresight_used_round == Some(combat.round.saturating_sub(1))
    }));
}

#[test]
fn declining_movement_condition_foresight_applies_failure_and_damage() {
    let (mut engine, ruleset, magic, attacker) =
        additional_opponent_movement_save_engine(false, -100);
    let before = engine.state().clone();
    let offered = engine.dispatch(GameCommand::CombatAction {
        action: crate::CombatAction::EndTurn,
    });
    let paused = engine.state().clone();
    assert!(
        paused
            .combat
            .as_ref()
            .unwrap()
            .pending_additional_opponent_condition_foresight
            .is_some(),
        "movement prompt was not stored: {offered:#?}"
    );
    let declined = engine.dispatch(GameCommand::DeclineCombatReaction);
    assert!(
        offered.iter().any(|event| matches!(
            event,
            GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
                if pending.attacker == attacker && pending.movement_trigger.is_some()
        )),
        "movement prompt was not offered: {offered:#?}"
    );
    assert!(
        declined.iter().any(|event| matches!(
            event,
            GameEvent::CombatConditionMovementSaveResolved {
                target: CombatTarget::AdditionalOpponent(target),
                success: false,
                ..
            } if *target == attacker
        )),
        "movement save did not resolve after decline: {declined:#?}"
    );
    assert!(declined.iter().any(|event| matches!(
        event,
        GameEvent::CombatDamageApplied {
            target: CombatTarget::AdditionalOpponent(target),
            amount,
            ..
        } if *target == attacker && *amount > 0
    )));
    assert!(engine.state().combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|active| {
            active.target == CombatTarget::AdditionalOpponent(attacker)
                && active.condition.as_str() == "test.condition.staggered"
        })
    }));

    assert_condition_save_events_replay(
        &before,
        &offered,
        Some(&paused),
        &declined,
        engine.state(),
        &ruleset,
        &magic,
    );
}

#[test]
fn legacy_pending_condition_save_timing_deserializes_as_some() {
    let pending: crate::PendingAdditionalOpponentConditionForesight = ron::from_str(
        r#"(attacker:OpponentId(73),condition:"test.condition.old",condition_index:0,ability:"core.ability.wisdom",dc:10,timing:spend_action,modifier:0,mode:Normal,auto_failed:false)"#,
    )
    .expect("older pending saves store timing as a non-optional enum");
    assert_eq!(pending.timing, crate::ConditionSaveTiming::SpendAction);
    assert!(pending.movement_trigger.is_none());
}

fn additional_opponent_movement_save_engine(
    with_second_trigger: bool,
    first_modifier: i8,
) -> (GameEngine, RulesetCatalog, MagicRules, OpponentId) {
    let (mut state, mut ruleset, _) = level_up_fixture().expect("fixture should be valid");
    install_foresight_duel(&mut state, &mut ruleset).expect("the player should know Foresight");
    let attacker = OpponentId(73);
    let dexterity = ContentId::new("core.ability.dexterity").expect("valid ability ID");
    let strength = ContentId::new("core.ability.strength").expect("valid ability ID");
    let first_condition =
        ContentId::new("test.condition.first-movement-ward").expect("valid condition ID");
    let second_condition =
        ContentId::new("test.condition.second-movement-ward").expect("valid condition ID");
    let failure_condition = ContentId::new("test.condition.staggered").expect("valid condition ID");
    ruleset.conditions.push(ConditionDefinition {
        id: failure_condition.clone(),
        title: "Staggered".to_owned(),
        description: "A test movement failure condition.".to_owned(),
        prevents_actions: false,
        prevents_hostile_actions: false,
        ends_when_harmed_by_player: false,
        attack_rolls_against: None,
        attack_rolls_by: None,
        auto_fail_saves: Vec::new(),
        disadvantage_on_saves: Vec::new(),
        saving_throw_damage_adjustment: None,
        tags: Vec::new(),
        saving_throw_advantage_against: Vec::new(),
        sustained_action: None,
        action_escape_ability: None,
        movement_restriction: None,
        armor_class_modifier: None,
        saving_throw_modifiers: std::collections::BTreeMap::new(),
        movement_trigger: None,
        stabilization_check: None,
    });
    ruleset.conditions.push(movement_trigger_definition(
        first_condition.clone(),
        "First movement ward",
        dexterity.clone(),
        failure_condition.clone(),
    ));
    if with_second_trigger {
        ruleset.conditions.push(movement_trigger_definition(
            second_condition.clone(),
            "Second movement ward",
            strength.clone(),
            failure_condition,
        ));
    }

    let mut setup = state
        .combat
        .as_ref()
        .expect("the fixture should have a duel")
        .setup
        .clone();
    let mut opponent = additional_attack_definition(attacker, "Moving training shade", true);
    opponent.position_feet = 40;
    opponent.targeting.distance_feet = 40;
    opponent.movement_speed_feet = 25;
    opponent
        .saving_throw_modifiers
        .insert(dexterity, first_modifier);
    if with_second_trigger {
        opponent.saving_throw_modifiers.insert(strength, 30);
    }
    setup.additional_opponents.push(opponent);
    state.combat = Some(CombatState::from_setup(setup));
    let combat = state
        .combat
        .as_mut()
        .expect("the fixture should have a duel");
    combat.bonus_action_used = true;
    combat
        .conditions
        .push(movement_condition(attacker, first_condition, 10));
    if with_second_trigger {
        combat
            .conditions
            .push(movement_condition(attacker, second_condition, 10));
    }

    let magic = MagicRules::default();
    let engine = GameEngine::new_with_magic_rules(
        state,
        42,
        InventoryRules::default(),
        ruleset.clone(),
        LootRules::default(),
        magic.clone(),
    );
    (engine, ruleset, magic, attacker)
}

fn movement_trigger_definition(
    id: ContentId,
    title: &str,
    ability: ContentId,
    failure_condition: ContentId,
) -> ConditionDefinition {
    ConditionDefinition {
        id,
        title: title.to_owned(),
        description: "An active condition that calls for a save on movement.".to_owned(),
        prevents_actions: false,
        prevents_hostile_actions: false,
        ends_when_harmed_by_player: false,
        attack_rolls_against: None,
        attack_rolls_by: None,
        auto_fail_saves: Vec::new(),
        disadvantage_on_saves: Vec::new(),
        saving_throw_damage_adjustment: None,
        tags: Vec::new(),
        saving_throw_advantage_against: Vec::new(),
        sustained_action: None,
        action_escape_ability: None,
        movement_restriction: None,
        armor_class_modifier: None,
        saving_throw_modifiers: std::collections::BTreeMap::new(),
        movement_trigger: Some(ConditionMovementTrigger {
            ability,
            condition_on_failure: failure_condition,
            condition_rounds: 2,
            damage_on_failure: SpellDelayedDamage {
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                extra_die_per_slot: None,
                damage_type: ContentId::new("test.damage.force").expect("valid damage ID"),
            },
        }),
        stabilization_check: None,
    }
}

fn movement_condition(target: OpponentId, condition: ContentId, dc: u8) -> CombatCondition {
    CombatCondition {
        appearance_description: None,
        target: CombatTarget::AdditionalOpponent(target),
        condition,
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 3,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: Some(dc),
        pending_damage: None,
        sustained_cast: None,
    }
}

fn assert_condition_save_events_replay(
    initial: &GameState,
    offered: &[GameEvent],
    paused: Option<&GameState>,
    resolved: &[GameEvent],
    expected: &GameState,
    ruleset: &RulesetCatalog,
    magic: &MagicRules,
) {
    let mut replay = initial.clone();
    apply_events_with_magic_rules(
        &mut replay,
        offered,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        magic,
    );
    if let Some(paused) = paused {
        assert_eq!(replay.combat, paused.combat);
    }
    apply_events_with_magic_rules(
        &mut replay,
        resolved,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        magic,
    );
    assert_eq!(replay.combat, expected.combat);
    assert_eq!(replay.foresight_rolls, expected.foresight_rolls);
    assert_eq!(replay.rng_counter, expected.rng_counter);
}

#[test]
fn declining_added_opponent_condition_foresight_keeps_the_pool() {
    let (mut engine, _, _, _) = additional_opponent_condition_save_engine();
    let offered = engine.dispatch(GameCommand::CombatAction {
        action: crate::CombatAction::EndTurn,
    });
    assert!(offered.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { .. }
    )));

    let declined = engine.dispatch(GameCommand::DeclineCombatReaction);
    assert!(
        declined
            .iter()
            .any(|event| matches!(event, GameEvent::CombatReactionDeclined))
    );
    assert!(
        declined
            .iter()
            .any(|event| matches!(event, GameEvent::CombatConditionSaveResolved { .. }))
    );
    assert!(
        !declined
            .iter()
            .any(|event| matches!(event, GameEvent::ForesightCombatRollUsed { .. }))
    );
    assert_eq!(engine.state().foresight_rolls, [20, 3]);
    assert!(engine.state().combat.as_ref().is_some_and(|combat| {
        combat
            .pending_additional_opponent_condition_foresight
            .is_none()
    }));
}

fn additional_opponent_condition_save_engine()
-> (GameEngine, RulesetCatalog, MagicRules, OpponentId) {
    additional_opponent_condition_save_engine_with_timing(crate::ConditionSaveTiming::SpendAction)
}

fn additional_opponent_condition_save_engine_with_timing(
    timing: crate::ConditionSaveTiming,
) -> (GameEngine, RulesetCatalog, MagicRules, OpponentId) {
    let (mut state, mut ruleset, _) = level_up_fixture().expect("fixture should be valid");
    install_foresight_duel(&mut state, &mut ruleset).expect("the player should know Foresight");
    let attacker = OpponentId(73);
    let condition = ContentId::new("test.condition.immobilized").expect("valid condition ID");
    let ability = ContentId::new("core.ability.wisdom").expect("valid ability ID");
    ruleset.conditions.push(ConditionDefinition {
        id: condition.clone(),
        title: "Immobilized".to_owned(),
        description: "A test condition that uses its action to attempt an ending save.".to_owned(),
        prevents_actions: true,
        prevents_hostile_actions: false,
        ends_when_harmed_by_player: false,
        attack_rolls_against: None,
        attack_rolls_by: None,
        auto_fail_saves: Vec::new(),
        disadvantage_on_saves: Vec::new(),
        saving_throw_damage_adjustment: None,
        tags: vec![crate::ConditionTag::SavingThrowPenaltyDie { sides: 4 }],
        saving_throw_advantage_against: Vec::new(),
        sustained_action: None,
        action_escape_ability: None,
        movement_restriction: None,
        armor_class_modifier: None,
        saving_throw_modifiers: std::collections::BTreeMap::new(),
        movement_trigger: None,
        stabilization_check: None,
    });
    let mut setup = state
        .combat
        .as_ref()
        .expect("the fixture should have a duel")
        .setup
        .clone();
    setup
        .additional_opponents
        .push(additional_attack_definition(
            attacker,
            "Second training shade",
            true,
        ));
    if let Some(opponent) = setup.additional_opponents.last_mut() {
        opponent.saving_throw_modifiers.insert(ability.clone(), 0);
    }
    state.combat = Some(CombatState::from_setup(setup));
    let combat = state
        .combat
        .as_mut()
        .expect("the fixture should have a duel");
    combat.bonus_action_used = true;
    combat.conditions.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::AdditionalOpponent(attacker),
        condition,
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 3,
        ends_on_save: Some(ability),
        save_timing: timing,
        save_dc: Some(10),
        pending_damage: None,
        sustained_cast: None,
    });
    let magic = MagicRules::default();
    let engine = GameEngine::new_with_magic_rules(
        state,
        42,
        InventoryRules::default(),
        ruleset.clone(),
        LootRules::default(),
        magic.clone(),
    );
    (engine, ruleset, magic, attacker)
}

/// Builds a visible additional opponent and a spell with a targeted save.
fn additional_opponent_save_engine() -> (
    GameEngine,
    RulesetCatalog,
    MagicRules,
    OpponentId,
    ContentId,
) {
    let (mut state, mut ruleset, _) = level_up_fixture().expect("fixture should be valid");
    install_foresight_duel(&mut state, &mut ruleset).expect("the player should know Foresight");
    let ability = ContentId::new("core.ability.strength").expect("valid ability ID");
    let opponent_id = OpponentId(73);
    let mut setup = state
        .combat
        .as_ref()
        .expect("the fixture should have a duel")
        .setup
        .clone();
    setup.additional_opponents.push(DuelOpponentDefinition {
        id: opponent_id,
        name: "Second training shade".to_owned(),
        hit_points: 100,
        armor_class: 10,
        attack: DuelOpponentAttack {
            attack_bonus: 0,
            damage: crate::DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: 5,
        attack_range_feet: 5,
        position_feet: 25,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 25,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        },
        saving_throw_modifiers: [(ability.clone(), 20)].into(),
        identical_to: None,
    });
    state.combat = Some(CombatState::from_setup(setup));

    let spell = &mut ruleset.spells[2];
    let spell_id = spell.id.clone();
    spell.casting.targets = crate::SpellTargets::VisibleCreatureWithin { feet: 60 };
    spell.effects = vec![SpellEffect::SavingThrow {
        ability,
        on_success: vec![SpellEffect::Damage {
            dice: vec![DiceGroup { count: 1, sides: 4 }],
            damage_type: ContentId::new("test.damage.force").expect("valid damage type"),
            double_damage_to_magic_resistance: false,
        }],
        on_failure: Vec::new(),
        half_damage_on_success: false,
        upcast: Vec::new(),
    }];
    let magic = MagicRules::default();
    let engine = GameEngine::new_with_magic_rules(
        state,
        42,
        InventoryRules::default(),
        ruleset.clone(),
        LootRules::default(),
        magic.clone(),
    );
    (engine, ruleset, magic, opponent_id, spell_id)
}

fn additional_opponent_attack_engine(
    visible: bool,
    second_opponent: bool,
) -> (GameEngine, RulesetCatalog, MagicRules, Vec<OpponentId>) {
    let (mut state, mut ruleset, _) = level_up_fixture().expect("fixture should be valid");
    install_foresight_duel(&mut state, &mut ruleset).expect("the player should know Foresight");
    let mut setup = state
        .combat
        .as_ref()
        .expect("the fixture should have a duel")
        .setup
        .clone();
    let first = OpponentId(73);
    setup
        .additional_opponents
        .push(additional_attack_definition(
            first,
            "Second training shade",
            visible,
        ));
    let mut attackers = vec![first];
    if second_opponent {
        let second = OpponentId(74);
        setup
            .additional_opponents
            .push(additional_attack_definition(
                second,
                "Third training shade",
                true,
            ));
        attackers.push(second);
    }
    state.combat = Some(CombatState::from_setup(setup));
    state
        .combat
        .as_mut()
        .expect("the fixture should have a duel")
        .bonus_action_used = true;
    let magic = MagicRules::default();
    let engine = GameEngine::new_with_magic_rules(
        state,
        42,
        InventoryRules::default(),
        ruleset.clone(),
        LootRules::default(),
        magic.clone(),
    );
    (engine, ruleset, magic, attackers)
}

fn additional_attack_definition(
    id: OpponentId,
    name: &str,
    visible: bool,
) -> DuelOpponentDefinition {
    DuelOpponentDefinition {
        id,
        name: name.to_owned(),
        hit_points: 100,
        armor_class: 10,
        attack: DuelOpponentAttack {
            attack_bonus: 0,
            damage: crate::DiceRollRequest {
                label: format!("{name} damage"),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: 5,
        attack_range_feet: 5,
        position_feet: 5,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        },
        saving_throw_modifiers: std::collections::BTreeMap::new(),
        identical_to: None,
    }
}
