//! Replay and turn-flow coverage for the post-attack offhand choice.

use super::{
    CombatAction, GameCommand, GameEvent, LootRules, apply_events_with_magic_rules,
    two_weapon_fighting_engine,
};

#[test]
fn light_weapon_attack_pauses_for_optional_offhand_choice() {
    let mut engine = two_weapon_fighting_engine(17, false, 14);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(events.contains(&GameEvent::CombatOffhandAttackOffered));
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_offhand_attack
    );
    assert_eq!(engine.state().combat.as_ref().unwrap().round, 1);
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::CombatAttackResolved {
            attacker: super::CombatActor::Enemy,
            ..
        }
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
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}

#[test]
fn offered_offhand_attack_uses_bonus_action_and_resumes_enemy_turn() {
    let mut engine = two_weapon_fighting_engine(29, false, 14);
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let before_follow_up = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeWithOffhand,
    });

    assert!(events.contains(&GameEvent::CombatOffhandAttackStarted));
    let combat = engine.state().combat.as_ref().unwrap();
    assert!(!combat.pending_offhand_attack);
    assert!(combat.round >= 2);

    let mut replayed = before_follow_up;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}

#[test]
fn declining_offhand_attack_clears_prompt_without_spending_bonus_action() {
    let mut engine = two_weapon_fighting_engine(31, false, 14);
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let before_end_turn = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::EndTurn,
    });

    assert!(events.contains(&GameEvent::CombatOffhandAttackDeclined));
    let combat = engine.state().combat.as_ref().unwrap();
    assert!(!combat.pending_offhand_attack);
    assert!(!combat.bonus_action_used);
    assert!(combat.round >= 2);

    let mut replayed = before_end_turn;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}

#[test]
fn pending_offhand_prompt_rejects_unrelated_combat_actions() {
    let mut engine = two_weapon_fighting_engine(41, false, 14);
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::AttemptEscape,
    });

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, before.combat);
    assert_eq!(engine.state().rng_counter, before.rng_counter);
}

#[test]
fn pending_offhand_prompt_allows_choice_navigation() {
    let mut engine = two_weapon_fighting_engine(42, false, 14);
    engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let before_selection = engine.state().selected_choice;

    let events = engine.dispatch(GameCommand::SelectNextChoice { choice_count: 2 });

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::ChoiceSelectionChanged { previous, current }
            if *previous == before_selection && *current == (before_selection + 1) % 2
    )));
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_offhand_attack
    );
}

#[test]
fn a_spent_bonus_action_prevents_the_offhand_prompt() {
    let mut engine = two_weapon_fighting_engine(43, false, 14);
    engine.state.combat.as_mut().unwrap().bonus_action_used = true;

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(!events.contains(&GameEvent::CombatOffhandAttackOffered));
    assert!(
        !engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_offhand_attack
    );
}

#[test]
fn old_combat_snapshots_default_the_pending_offhand_prompt_to_closed() {
    let engine = two_weapon_fighting_engine(37, false, 14);
    let saved = ron::to_string(engine.state()).unwrap();

    let restored: super::GameState = ron::from_str(&saved).unwrap();

    assert!(!restored.combat.unwrap().pending_offhand_attack);
}
