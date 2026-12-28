use super::{
    CharacterChoiceKind, CharacterOptionDefinition, CombatAction, CombatTarget, ContentId,
    CreationCategoryDefinition, GameCommand, GameEngine, GameEvent, LootRules,
    apply_events_with_magic_rules, weapon_strike_engine,
};
use crate::RuleValue;

fn configure_graze(engine: &mut GameEngine, selected: bool) {
    let item = engine.ruleset_catalog.items.last_mut().unwrap();
    let weapon_id = item.id.clone();
    item.weapon_profile.as_mut().unwrap().mastery = Some(crate::WeaponMasteryProperty::Graze);

    let category_id = ContentId::new("test.category.weapon-mastery").unwrap();
    let option_id = ContentId::new("test.option.mastery-training-sword").unwrap();
    engine
        .ruleset_catalog
        .creation_categories
        .push(CreationCategoryDefinition {
            id: category_id.clone(),
            title: "Weapon Mastery".to_owned(),
            kind: CharacterChoiceKind::WeaponMastery,
            minimum: 0,
            maximum: 1,
            creation_minimum: None,
            options: vec![option_id.clone()],
            prerequisites: Vec::new(),
            deferred_recipe_choice: false,
            deferred_feature_choice: false,
        });
    engine
        .ruleset_catalog
        .options
        .push(CharacterOptionDefinition {
            id: option_id.clone(),
            category: category_id.clone(),
            title: "Training sword".to_owned(),
            description: "A test weapon with Graze mastery.".to_owned(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
            features: Vec::new(),
            values: [("weapon".to_owned(), RuleValue::Id(weapon_id))]
                .into_iter()
                .collect(),
            metamagic: None,
        });
    if selected {
        engine
            .state
            .character
            .as_mut()
            .unwrap()
            .selections
            .insert(category_id, vec![option_id]);
    }
    let combat = engine.state.combat.as_mut().unwrap();
    combat.setup.enemy_ac = 30;
    combat.enemy_hp = 100;
}

#[test]
fn selected_graze_deals_only_the_ability_modifier_on_a_miss_and_replays() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_graze(&mut engine, true);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatAttackResolved {
            attacker: crate::CombatActor::Player,
            hit: false,
            ..
        }
    )));
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatDamageApplied {
            target: CombatTarget::Enemy,
            amount: 2,
            damage_adjustment: Some(adjustment),
            ..
        } if adjustment.rolled_damage == 2
    )));
    assert_eq!(engine.state().combat.as_ref().unwrap().enemy_hp, 98);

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
}

#[test]
fn an_unmastered_graze_weapon_does_not_damage_on_a_miss() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_graze(&mut engine, false);

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatAttackResolved { hit: false, .. }))
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatDamageApplied { .. }))
    );
    assert_eq!(engine.state().combat.as_ref().unwrap().enemy_hp, 100);
}
