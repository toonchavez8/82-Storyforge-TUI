use super::{
    GameCommand, GameEngine, GameEvent, GameState, InventoryRules, LootRules, MagicRules, Money,
    RulesetCatalog, apply_events_with_magic_rules,
};
use crate::CharacterAggregate;

#[test]
fn installed_character_grants_creation_money_once_and_replays_after_save() {
    let scene = crate::ContentId::new("test.scene.start").unwrap();
    let mut character = CharacterAggregate::new(
        crate::ContentId::new("test.ruleset").unwrap(),
        "test-fingerprint".to_owned(),
    );
    character.starting_money = Money::new(11).unwrap();
    let ruleset = RulesetCatalog::default();
    let mut engine = GameEngine::new_with_ruleset(
        GameState::new(scene.clone()),
        42,
        InventoryRules::default(),
        ruleset.clone(),
    );

    let events = engine.dispatch(GameCommand::InstallCharacterAggregate {
        character: Box::new(character),
    });

    assert!(matches!(
        events.as_slice(),
        [
            GameEvent::CharacterAggregateInstalled { .. },
            GameEvent::CharacterStartingMoneyGranted {
                amount,
                previous,
                current,
            }
        ] if amount.minor_units() == 11
            && previous == &Money::ZERO
            && current.minor_units() == 11
    ));
    assert_eq!(engine.state().money.minor_units(), 11);

    let saved_events = ron::to_string(&events).expect("events should be save-compatible");
    let restored_events: Vec<GameEvent> =
        ron::from_str(&saved_events).expect("saved events should deserialize");
    let mut replayed = GameState::new(scene);
    apply_events_with_magic_rules(
        &mut replayed,
        &restored_events,
        &InventoryRules::default(),
        &LootRules::default(),
        &ruleset,
        &MagicRules::default(),
    );

    assert_eq!(replayed.money, engine.state().money);
    assert_eq!(replayed.money.minor_units(), 11);
}

#[test]
fn starting_money_overflow_rejects_character_install_without_mutation() {
    let scene = crate::ContentId::new("test.scene.start").unwrap();
    let mut character = CharacterAggregate::new(
        crate::ContentId::new("test.ruleset").unwrap(),
        "test-fingerprint".to_owned(),
    );
    character.starting_money = Money::new(1).unwrap();
    let mut state = GameState::new(scene);
    state.money = Money::new(i64::MAX).unwrap();
    let mut engine = GameEngine::new_with_ruleset(
        state,
        42,
        InventoryRules::default(),
        RulesetCatalog::default(),
    );

    let events = engine.dispatch(GameCommand::InstallCharacterAggregate {
        character: Box::new(character),
    });

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().money.minor_units(), i64::MAX);
    assert!(engine.state().character.is_none());
}
