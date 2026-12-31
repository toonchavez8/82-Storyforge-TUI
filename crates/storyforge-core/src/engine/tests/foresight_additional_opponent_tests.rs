//! Foresight targeting and replay for stable-ID additional opponents.

use super::{assert_forged_foresight_spell_rejected, install_foresight_duel, level_up_fixture};
use crate::{
    CombatState, CombatTarget, ContentId, DiceGroup, DuelCreatureKind, DuelOpponent,
    DuelOpponentAttack, DuelOpponentDefinition, GameCommand, GameEngine, GameEvent, GameState,
    InventoryRules, LootRules, MagicRules, OpponentId, RollMode, RulesetCatalog, SpellEffect,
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
    assert!(used.iter().any(|event| matches!(
        event,
        GameEvent::ForesightCombatRollUsed { index: 0, roll }
            if roll.request.label == "Second training shade attack" && roll.dice[0].value == 20
    )));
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
