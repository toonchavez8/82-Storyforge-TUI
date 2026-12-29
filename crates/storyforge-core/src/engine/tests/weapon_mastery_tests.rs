use super::{
    CharacterChoiceKind, CharacterOptionDefinition, CombatAction, CombatTarget, ContentId,
    CreationCategoryDefinition, GameCommand, GameEngine, GameEvent, LootRules,
    apply_events_with_magic_rules, weapon_strike_engine,
};
use crate::RuleValue;

fn configure_mastery(
    engine: &mut GameEngine,
    selected: bool,
    mastery: crate::WeaponMasteryProperty,
    enemy_ac: u8,
) {
    let item = engine.ruleset_catalog.items.last_mut().unwrap();
    let weapon_id = item.id.clone();
    item.weapon_profile.as_mut().unwrap().mastery = Some(mastery);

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
            creation_maximum: None,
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
            description: format!("A test weapon with {mastery:?} mastery."),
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
    combat.setup.enemy_ac = enemy_ac;
    combat.enemy_hp = 100;
}

fn configure_graze(engine: &mut GameEngine, selected: bool) {
    configure_mastery(engine, selected, crate::WeaponMasteryProperty::Graze, 30);
}

fn configure_sap(engine: &mut GameEngine, selected: bool) {
    configure_mastery(engine, selected, crate::WeaponMasteryProperty::Sap, 1);
    engine
        .ruleset_catalog
        .conditions
        .push(crate::ConditionDefinition {
            id: ContentId::new("test.condition.sap").unwrap(),
            title: "Sap".to_owned(),
            description: "Disadvantage on the next attack roll.".to_owned(),
            prevents_actions: false,
            prevents_hostile_actions: false,
            ends_when_harmed_by_player: false,
            attack_rolls_against: None,
            attack_rolls_by: None,
            auto_fail_saves: Vec::new(),
            disadvantage_on_saves: Vec::new(),
            saving_throw_damage_adjustment: None,
            tags: vec![crate::ConditionTag::DisadvantageOnNextAttack],
            saving_throw_advantage_against: Vec::new(),
            sustained_action: None,
            action_escape_ability: None,
            movement_restriction: None,
            armor_class_modifier: None,
            saving_throw_modifiers: std::collections::BTreeMap::new(),
            movement_trigger: None,
            stabilization_check: None,
        });
}

fn configure_selected_sap(engine: &mut GameEngine) {
    configure_sap(engine, true);
}

fn configure_slow(engine: &mut GameEngine, selected: bool) {
    configure_mastery(engine, selected, crate::WeaponMasteryProperty::Slow, 1);
    engine
        .ruleset_catalog
        .conditions
        .push(crate::ConditionDefinition {
            id: ContentId::new("test.condition.slow").unwrap(),
            title: "Slow".to_owned(),
            description: "Speed is reduced by 10 feet.".to_owned(),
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
            movement_restriction: Some(crate::MovementRestriction::ReducedBy(10)),
            armor_class_modifier: None,
            saving_throw_modifiers: std::collections::BTreeMap::new(),
            movement_trigger: None,
            stabilization_check: None,
        });
}

fn configure_selected_slow(engine: &mut GameEngine) {
    configure_slow(engine, true);
}

fn configure_vex(engine: &mut GameEngine, selected: bool, enemy_ac: u8) {
    configure_mastery(
        engine,
        selected,
        crate::WeaponMasteryProperty::Vex,
        enemy_ac,
    );
    engine
        .ruleset_catalog
        .conditions
        .push(crate::ConditionDefinition {
            id: ContentId::new("test.condition.vex").unwrap(),
            title: "Vex".to_owned(),
            description: "Advantage on the next attack roll.".to_owned(),
            prevents_actions: false,
            prevents_hostile_actions: false,
            ends_when_harmed_by_player: false,
            attack_rolls_against: None,
            attack_rolls_by: Some(crate::RollMode::Advantage),
            auto_fail_saves: Vec::new(),
            disadvantage_on_saves: Vec::new(),
            saving_throw_damage_adjustment: None,
            tags: vec![crate::ConditionTag::AdvantageOnNextAttack],
            saving_throw_advantage_against: Vec::new(),
            sustained_action: None,
            action_escape_ability: None,
            movement_restriction: None,
            armor_class_modifier: None,
            saving_throw_modifiers: std::collections::BTreeMap::new(),
            movement_trigger: None,
            stabilization_check: None,
        });
}

fn configure_selected_vex(engine: &mut GameEngine) {
    configure_vex(engine, true, 1);
}

fn configure_topple(engine: &mut GameEngine, selected: bool) {
    configure_mastery(engine, selected, crate::WeaponMasteryProperty::Topple, 1);
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .enemy_saving_throw_modifiers
        .insert(ContentId::new("core.ability.constitution").unwrap(), 0);
    engine
        .ruleset_catalog
        .conditions
        .push(crate::ConditionDefinition {
            id: ContentId::new("test.condition.prone").unwrap(),
            title: "Prone".to_owned(),
            description: "Attacks against a nearby prone target have Advantage.".to_owned(),
            prevents_actions: false,
            prevents_hostile_actions: false,
            ends_when_harmed_by_player: false,
            attack_rolls_against: Some(crate::RollMode::Advantage),
            attack_rolls_by: Some(crate::RollMode::Disadvantage),
            auto_fail_saves: Vec::new(),
            disadvantage_on_saves: Vec::new(),
            saving_throw_damage_adjustment: None,
            tags: vec![crate::ConditionTag::Prone],
            saving_throw_advantage_against: Vec::new(),
            sustained_action: None,
            action_escape_ability: None,
            movement_restriction: None,
            armor_class_modifier: None,
            saving_throw_modifiers: std::collections::BTreeMap::new(),
            movement_trigger: None,
            stabilization_check: None,
        });
}

fn configure_push(engine: &mut GameEngine, selected: bool, size: Option<crate::CreatureSize>) {
    configure_mastery(engine, selected, crate::WeaponMasteryProperty::Push, 1);
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .opponent
        .as_mut()
        .unwrap()
        .size = size;
}

fn configure_nick(engine: &mut GameEngine, selected: bool, bonus_action_used: bool) {
    let main_id = engine.ruleset_catalog.items.last().unwrap().id.clone();
    let mut offhand = engine.ruleset_catalog.items.last().unwrap().clone();
    let offhand_id = ContentId::new("test.item.nick-sickle").unwrap();
    offhand.id = offhand_id.clone();
    let profile = offhand.weapon_profile.as_mut().unwrap();
    profile.light = true;
    profile.mastery = Some(crate::WeaponMasteryProperty::Nick);
    profile.damage_dice = vec![crate::DiceGroup { count: 1, sides: 4 }];
    profile.damage_type = ContentId::new("core.damage.slashing").unwrap();

    engine
        .ruleset_catalog
        .items
        .last_mut()
        .unwrap()
        .weapon_profile
        .as_mut()
        .unwrap()
        .light = true;
    let offhand_rules = engine.inventory_rules.get(&main_id).unwrap().clone();
    engine
        .inventory_rules
        .insert(offhand_id.clone(), offhand_rules)
        .unwrap();
    engine
        .inventory_rules
        .set_offhand_eligible(main_id.clone())
        .unwrap();
    engine
        .inventory_rules
        .set_offhand_eligible(offhand_id.clone())
        .unwrap();
    engine.ruleset_catalog.items.push(offhand);
    engine.state.inventory = crate::Inventory::new(2);
    engine.state.equipment = crate::Equipment::default();
    let main = engine
        .state
        .inventory
        .add_unique_item(
            main_id,
            None,
            crate::ItemQuality::Standard,
            None,
            &engine.inventory_rules,
        )
        .unwrap();
    let offhand = engine
        .state
        .inventory
        .add_unique_item(
            offhand_id,
            None,
            crate::ItemQuality::Standard,
            None,
            &engine.inventory_rules,
        )
        .unwrap();
    engine
        .state
        .equipment
        .equip(&engine.state.inventory, main, &engine.inventory_rules)
        .unwrap();
    engine
        .state
        .equipment
        .equip_offhand_with_character(
            &engine.state.inventory,
            offhand,
            &engine.inventory_rules,
            None,
        )
        .unwrap();
    configure_mastery(engine, selected, crate::WeaponMasteryProperty::Nick, 1);
    engine.state.combat.as_mut().unwrap().enemy_hp = 200;
    engine.state.combat.as_mut().unwrap().bonus_action_used = bonus_action_used;
}

fn add_adjacent_opponent(engine: &mut GameEngine) -> CombatTarget {
    let id = crate::OpponentId(73);
    let mut setup = engine.state.combat.as_ref().unwrap().setup.clone();
    setup.enemy_hp = 100;
    setup.enemy_ac = 1;
    setup.additional_opponents = vec![crate::DuelOpponentDefinition {
        id,
        name: "Mastery target dummy".to_owned(),
        hit_points: 100,
        armor_class: 1,
        attack: crate::DuelOpponentAttack {
            attack_bonus: -20,
            damage: crate::DiceRollRequest {
                label: "target dummy damage".to_owned(),
                dice: vec![crate::DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: 0,
        attack_range_feet: 5,
        position_feet: -5,
        targeting: crate::DuelOpponent {
            kind: crate::DuelCreatureKind::Humanoid,
            distance_feet: 5,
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
    }];
    engine.state.combat = Some(crate::CombatState::from_setup(setup));
    CombatTarget::AdditionalOpponent(id)
}

fn replay_targeted_mastery(
    engine: &GameEngine,
    state: &mut crate::GameState,
    events: &[GameEvent],
) {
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

fn assert_vex_target_binding(engine: &mut GameEngine, target: CombatTarget) {
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .conditions
        .iter_mut()
        .find(|condition| condition.condition == ContentId::new("test.condition.vex").unwrap())
        .unwrap()
        .rounds_remaining = 10;
    let profile = engine
        .ruleset_catalog
        .items
        .last()
        .unwrap()
        .weapon_profile
        .as_ref()
        .unwrap();
    for (attack_target, expected_mode) in [
        (CombatTarget::Enemy, crate::RollMode::Normal),
        (target, crate::RollMode::Advantage),
    ] {
        assert_eq!(
            super::super::weapon_strike_attack_mode_at_target(
                &engine.state,
                profile,
                &engine.ruleset_catalog,
                attack_target,
            ),
            expected_mode
        );
    }

    engine.state.combat.as_mut().unwrap().setup.enemy_ac = 255;
    let wrong_target_events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::WeaponStrike,
        target: CombatTarget::Enemy,
    });
    let wrong_target_mode = wrong_target_events.iter().find_map(|event| match event {
        GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike attack" => {
            Some(roll.request.mode)
        }
        _ => None,
    });
    assert_eq!(wrong_target_mode, Some(crate::RollMode::Normal));
    assert_eq!(
        engine.state.combat.as_ref().unwrap().vex_target,
        Some(target)
    );

    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .additional_opponents[0]
        .armor_class = 255;
    let matching_target_events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::WeaponStrike,
        target,
    });
    let matching_target_mode = matching_target_events.iter().find_map(|event| match event {
        GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike attack" => {
            Some(roll.request.mode)
        }
        _ => None,
    });
    assert_eq!(matching_target_mode, Some(crate::RollMode::Advantage));
    let combat = engine.state.combat.as_ref().unwrap();
    assert_eq!(combat.vex_target, None);
    assert!(
        !combat.conditions.iter().any(|condition| {
            condition.condition == ContentId::new("test.condition.vex").unwrap()
        })
    );
}

fn configure_extra_attack(engine: &mut GameEngine) {
    let feature = ContentId::new("test.feature.topple-extra-attack").unwrap();
    engine
        .ruleset_catalog
        .features
        .push(crate::FeatureDefinition {
            id: feature.clone(),
            title: "Extra Attack".to_owned(),
            description: "Test a follow-up attack in the same action.".to_owned(),
            prerequisites: Vec::new(),
            effects: vec![crate::AtomicEffect::AttackActionAttackCount { attacks: 2 }],
        });
    engine
        .state
        .character
        .as_mut()
        .unwrap()
        .features
        .insert(feature);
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

#[test]
fn selected_sap_applies_to_the_enemy_next_attack_and_replays() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_sap(&mut engine, true);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    let sap_index = events
        .iter()
        .position(|event| matches!(event, GameEvent::CombatWeaponMasterySapApplied { .. }))
        .expect("a selected Sap hit should record its condition");
    let enemy_attack = events[sap_index + 1..]
        .iter()
        .find_map(|event| match event {
            GameEvent::DiceRolled { roll }
                if roll.request.label != "Weapon strike attack"
                    && roll.request.label.ends_with(" attack") =>
            {
                Some(roll)
            }
            _ => None,
        })
        .expect("the enemy should make its attack after Sap resolves");
    assert_eq!(enemy_attack.request.mode, crate::RollMode::Disadvantage);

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
fn unmastered_sap_weapon_does_not_impose_disadvantage() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_sap(&mut engine, false);

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasterySapApplied { .. }))
    );
    assert!(events.iter().all(|event| !matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label.ends_with(" attack")
                && roll.request.label != "Weapon strike attack"
                && roll.request.mode == crate::RollMode::Disadvantage
    )));
}

#[test]
fn selected_slow_reduces_enemy_approach_and_replays() {
    let mut engine = weapon_strike_engine(30, 16, false);
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .movement
        .as_mut()
        .unwrap()
        .enemy_attack_range_feet = 5;
    let profile = engine
        .ruleset_catalog
        .items
        .last_mut()
        .unwrap()
        .weapon_profile
        .as_mut()
        .unwrap();
    profile.reach_feet = 600;
    profile.normal_range_feet = Some(150);
    configure_slow(&mut engine, true);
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
        GameEvent::CombatWeaponMasterySlowApplied { condition, .. }
            if condition.condition.as_str() == "test.condition.slow"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatMoved {
            actor: crate::CombatActor::Enemy,
            previous_distance_feet: 30,
            current_distance_feet: 10,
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
}

#[test]
fn unmastered_slow_weapon_does_not_reduce_enemy_speed() {
    let mut engine = weapon_strike_engine(30, 16, false);
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .movement
        .as_mut()
        .unwrap()
        .enemy_attack_range_feet = 5;
    let profile = engine
        .ruleset_catalog
        .items
        .last_mut()
        .unwrap()
        .weapon_profile
        .as_mut()
        .unwrap();
    profile.reach_feet = 600;
    profile.normal_range_feet = Some(150);
    configure_slow(&mut engine, false);

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasterySlowApplied { .. }))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatMoved {
            actor: crate::CombatActor::Enemy,
            previous_distance_feet: 30,
            current_distance_feet: 5,
            ..
        }
    )));
}

#[test]
fn slow_requires_positive_damage_against_a_living_target() {
    let mut engine = weapon_strike_engine(30, 16, false);
    configure_slow(&mut engine, true);
    let character = engine.state.character.as_ref().unwrap();
    let weapon_id = engine.ruleset_catalog.items.last().unwrap().id.clone();
    let catalog = &engine.ruleset_catalog;

    assert!(
        crate::weapon_mastery::slow_application_event(
            character,
            catalog,
            &weapon_id,
            crate::EquipmentSlot::Weapon,
            0,
            100,
            CombatTarget::Enemy,
        )
        .is_none()
    );
    assert!(
        crate::weapon_mastery::slow_application_event(
            character,
            catalog,
            &weapon_id,
            crate::EquipmentSlot::Weapon,
            5,
            0,
            CombatTarget::Enemy,
        )
        .is_none()
    );
}

#[test]
fn selected_vex_advantages_the_next_attack_and_replays() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_vex(&mut engine, true, 1);
    let extra_attack = ContentId::new("test.feature.extra-attack").unwrap();
    engine
        .ruleset_catalog
        .features
        .push(crate::FeatureDefinition {
            id: extra_attack.clone(),
            title: "Extra Attack".to_owned(),
            description: "Test the next attack inside one action.".to_owned(),
            prerequisites: Vec::new(),
            effects: vec![crate::AtomicEffect::AttackActionAttackCount { attacks: 2 }],
        });
    engine
        .state
        .character
        .as_mut()
        .unwrap()
        .features
        .insert(extra_attack);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    let attack_modes = events
        .iter()
        .filter_map(crate::engine::foresight_combat::attack_roll)
        .filter(|roll| roll.request.label == "Weapon strike attack")
        .map(|roll| roll.request.mode)
        .collect::<Vec<_>>();
    assert_eq!(
        attack_modes,
        [crate::RollMode::Normal, crate::RollMode::Advantage]
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, GameEvent::CombatWeaponMasteryVexApplied { .. }))
            .count(),
        2
    );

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
fn vex_is_consumed_by_the_next_attack_even_when_that_attack_misses() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_vex(&mut engine, true, 1);
    let first = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    assert!(
        first
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasteryVexApplied { .. }))
    );
    engine.state.combat.as_mut().unwrap().setup.enemy_ac = 100;
    let before_next_attack = engine.state().clone();

    let next = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    let attack_roll = next
        .iter()
        .find_map(crate::engine::foresight_combat::attack_roll);
    assert_eq!(
        attack_roll.map(|roll| roll.request.mode),
        Some(crate::RollMode::Advantage)
    );
    assert!(
        !next
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasteryVexApplied { .. }))
    );
    assert!(
        engine
            .state
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .all(|condition| {
                condition.target != CombatTarget::Player
                    || condition.condition.as_str() != "test.condition.vex"
            })
    );

    let mut replayed = before_next_attack;
    apply_events_with_magic_rules(
        &mut replayed,
        &next,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(replayed.combat, engine.state().combat);
}

#[test]
fn vex_requires_positive_damage_to_a_living_target() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_vex(&mut engine, true, 1);
    let character = engine.state.character.as_ref().unwrap();
    let weapon_id = engine.ruleset_catalog.items.last().unwrap().id.clone();
    let catalog = &engine.ruleset_catalog;

    assert!(
        crate::weapon_mastery::vex_application_event(
            character,
            catalog,
            &weapon_id,
            crate::EquipmentSlot::Weapon,
            0,
            100,
            CombatTarget::Enemy,
        )
        .is_none()
    );
    assert!(
        crate::weapon_mastery::vex_application_event(
            character,
            catalog,
            &weapon_id,
            crate::EquipmentSlot::Weapon,
            1,
            0,
            CombatTarget::Enemy,
        )
        .is_none()
    );
}

#[test]
fn selected_topple_replays_its_save_and_prone_advantage() {
    let seed = (0..256)
        .find(|seed| {
            let mut engine = weapon_strike_engine(5, *seed, false);
            configure_topple(&mut engine, true);
            configure_extra_attack(&mut engine);
            let events = engine.dispatch(GameCommand::CombatAction {
                action: CombatAction::WeaponStrike,
            });
            matches!(
                events.iter().find_map(|event| match event {
                    GameEvent::CombatWeaponMasteryToppleResolved { success, .. } => Some(*success),
                    _ => None,
                }),
                Some(false)
            )
        })
        .expect("a deterministic seed should fail Topple's save");
    let mut engine = weapon_strike_engine(5, seed, false);
    configure_topple(&mut engine, true);
    configure_extra_attack(&mut engine);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    let topple = events
        .iter()
        .find(|event| matches!(event, GameEvent::CombatWeaponMasteryToppleResolved { .. }))
        .expect("a selected Topple hit should record a Constitution save");
    assert!(matches!(
        topple,
        GameEvent::CombatWeaponMasteryToppleResolved {
            slot: crate::EquipmentSlot::Weapon,
            dc: 12,
            success: false,
            condition: Some(condition),
            ..
        } if condition.condition.as_str() == "test.condition.prone"
            && condition.target == CombatTarget::Enemy
    ));
    let player_attack_modes = events
        .iter()
        .filter_map(crate::engine::foresight_combat::attack_roll)
        .filter(|roll| roll.request.label == "Weapon strike attack")
        .map(|roll| roll.request.mode)
        .collect::<Vec<_>>();
    assert_eq!(
        player_attack_modes,
        [crate::RollMode::Normal, crate::RollMode::Advantage],
        "a follow-up attack should have Advantage against the Prone target"
    );
    let enemy_attack = events.iter().find_map(|event| match event {
        GameEvent::DiceRolled { roll }
            if roll.request.label.ends_with(" attack")
                && roll.request.label != "Weapon strike attack" =>
        {
            Some(roll)
        }
        _ => None,
    });
    assert_eq!(
        enemy_attack.map(|roll| roll.request.mode),
        Some(crate::RollMode::Disadvantage),
        "the Prone condition should disadvantage the enemy's attack"
    );
    assert!(engine.state().combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Enemy
                && condition.condition.as_str() == "test.condition.prone"
        })
    }));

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
fn unselected_topple_weapon_does_not_roll_a_save() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_topple(&mut engine, false);

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasteryToppleResolved { .. }))
    );
    assert!(!events.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label == "Weapon Topple: Constitution save"
    )));
}

#[test]
fn selected_topple_still_resolves_when_weapon_damage_is_immune() {
    let mut engine = weapon_strike_engine(5, 3, false);
    configure_topple(&mut engine, true);
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .enemy_damage_immunities
        .push(ContentId::new("core.damage.slashing").unwrap());
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatDamageApplied {
            target: CombatTarget::Enemy,
            amount: 0,
            ..
        }
    )));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasteryToppleResolved { .. }))
    );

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
fn selected_push_moves_an_eligible_opponent_and_replays_before_the_response() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_push(&mut engine, true, Some(crate::CreatureSize::Medium));
    let combat = engine.state.combat.as_mut().unwrap();
    let mut movement = combat.setup.movement.unwrap();
    movement.enemy_speed_feet = 0;
    combat.setup.movement = Some(movement);
    configure_extra_attack(&mut engine);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponMasteryPushApplied {
            slot: crate::EquipmentSlot::Weapon,
            previous_distance_feet: 5,
            pushed_feet: 10,
            current_distance_feet: 15,
            ..
        }
    )));
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                GameEvent::CombatAttackResolved {
                    attacker: crate::CombatActor::Player,
                    ..
                }
            ))
            .count(),
        1,
        "the pushed target is beyond the weapon's reach for Extra Attack"
    );
    assert_eq!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .setup
            .opponent
            .unwrap()
            .distance_feet,
        15
    );

    let mut replayed = before.clone();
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

    let mut tampered = events.clone();
    let push = tampered
        .iter_mut()
        .find_map(|event| match event {
            GameEvent::CombatWeaponMasteryPushApplied {
                current_distance_feet,
                ..
            } => Some(current_distance_feet),
            _ => None,
        })
        .unwrap();
    *push += 1;
    let mut rejected = before;
    apply_events_with_magic_rules(
        &mut rejected,
        &tampered,
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert_eq!(
        rejected
            .combat
            .as_ref()
            .unwrap()
            .setup
            .opponent
            .unwrap()
            .distance_feet,
        5,
        "replay must reject a forged Push distance"
    );
}

#[test]
fn push_still_moves_after_a_hit_that_deals_zero_damage() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_push(&mut engine, true, Some(crate::CreatureSize::Large));
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .enemy_damage_immunities
        .push(ContentId::new("core.damage.slashing").unwrap());
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatDamageApplied {
            target: CombatTarget::Enemy,
            amount: 0,
            ..
        }
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponMasteryPushApplied {
            pushed_feet: 10,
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
}

#[test]
fn push_requires_a_selected_weapon_and_known_size_no_larger_than_large() {
    for (selected, size) in [
        (false, Some(crate::CreatureSize::Medium)),
        (true, None),
        (true, Some(crate::CreatureSize::Huge)),
    ] {
        let mut engine = weapon_strike_engine(5, 42, false);
        configure_push(&mut engine, selected, size);

        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::WeaponStrike,
        });

        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatWeaponMasteryPushApplied { .. }))
        );
    }
}

#[test]
fn selected_nick_keeps_the_light_extra_attack_inside_the_attack_action() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_nick(&mut engine, true, false);
    assert!(engine.duel_two_weapon_fighting_available());
    assert!(engine.duel_nick_offhand_attack_available());
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeWithOffhand,
    });

    assert!(!matches!(
        events.first(),
        Some(GameEvent::CommandRejected { .. })
    ));
    let offhand_marker = events
        .iter()
        .position(|event| *event == GameEvent::CombatOffhandAttackStarted)
        .expect("the Light extra attack should be recorded");
    let player_attacks = events
        .iter()
        .filter(|event| {
            matches!(
                event,
                GameEvent::CombatAttackResolved {
                    attacker: crate::CombatActor::Player,
                    ..
                }
            )
        })
        .count();
    assert_eq!(
        player_attacks, 2,
        "Nick adds one attack after the Attack action"
    );

    let mut after_nick_marker = before.clone();
    apply_events_with_magic_rules(
        &mut after_nick_marker,
        &events[..=offhand_marker],
        &engine.inventory_rules,
        &LootRules::default(),
        &engine.ruleset_catalog,
        &engine.magic_rules,
    );
    assert!(
        !after_nick_marker.combat.as_ref().unwrap().bonus_action_used,
        "Nick keeps the Bonus Action available"
    );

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
fn an_unselected_nick_weapon_still_requires_the_bonus_action() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_nick(&mut engine, false, true);
    assert!(!engine.duel_two_weapon_fighting_available());
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeWithOffhand,
    });

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, before.combat);
    assert_eq!(engine.state().rng_counter, before.rng_counter);
}

#[test]
fn selected_nick_remains_available_after_the_bonus_action_is_spent() {
    let mut engine = weapon_strike_engine(5, 42, false);
    configure_nick(&mut engine, true, true);
    assert!(engine.duel_two_weapon_fighting_available());

    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeWithOffhand,
    });

    assert!(!matches!(
        events.first(),
        Some(GameEvent::CommandRejected { .. })
    ));
    assert!(events.contains(&GameEvent::CombatOffhandAttackStarted));
}

#[test]
fn condition_masteries_record_the_selected_added_opponent_and_replay() {
    let cases = [
        (731, configure_selected_sap as fn(&mut GameEngine)),
        (733, configure_selected_slow as fn(&mut GameEngine)),
        (737, configure_selected_vex as fn(&mut GameEngine)),
    ];
    for (seed, configure) in cases {
        let mut engine = weapon_strike_engine(5, seed, false);
        let target = add_adjacent_opponent(&mut engine);
        configure(&mut engine);
        assert!(engine.duel_weapon_strike_targets().contains(&target));
        let before = engine.state().clone();

        let events = engine.dispatch(GameCommand::CombatActionAtTarget {
            action: CombatAction::WeaponStrike,
            target,
        });

        let recorded_target = events.iter().find_map(|event| match event {
            GameEvent::CombatWeaponMasterySapApplied { condition, .. }
            | GameEvent::CombatWeaponMasterySlowApplied { condition, .. } => Some(condition.target),
            GameEvent::CombatWeaponMasteryVexApplied { attack_target, .. } => *attack_target,
            _ => None,
        });
        assert_eq!(recorded_target, Some(target), "events: {events:#?}");

        let mut replayed = before;
        replay_targeted_mastery(&engine, &mut replayed, &events);
        assert_eq!(replayed.combat, engine.state().combat);
        assert_eq!(replayed.rng_counter, engine.state().rng_counter);
        let serialized = ron::ser::to_string(&replayed).expect("mastery state should save");
        let restored: crate::GameState =
            ron::from_str(&serialized).expect("mastery state should resume");
        assert_eq!(restored.combat, replayed.combat);
        if seed == 737 {
            assert_vex_target_binding(&mut engine, target);
        }
    }
}

#[test]
fn legacy_vex_conditions_without_saved_targets_still_apply_to_the_primary_opponent() {
    let mut engine = weapon_strike_engine(5, 751, false);
    let additional_target = add_adjacent_opponent(&mut engine);
    configure_vex(&mut engine, true, 1);
    let condition = ContentId::new("test.condition.vex").unwrap();
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .conditions
        .push(crate::CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition,
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 2,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });

    let encoded = ron::ser::to_string(&engine.state).expect("legacy-shaped Vex state saves");
    assert!(!encoded.contains("vex_condition"));
    assert!(!encoded.contains("vex_target"));
    let restored: crate::GameState =
        ron::from_str(&encoded).expect("legacy Vex state should resume");
    let profile = engine
        .ruleset_catalog
        .items
        .last()
        .unwrap()
        .weapon_profile
        .as_ref()
        .unwrap();

    assert_eq!(
        super::super::weapon_strike_attack_mode_at_target(
            &restored,
            profile,
            &engine.ruleset_catalog,
            CombatTarget::Enemy,
        ),
        crate::RollMode::Advantage
    );
    assert_eq!(
        super::super::weapon_strike_attack_mode_at_target(
            &restored,
            profile,
            &engine.ruleset_catalog,
            additional_target,
        ),
        crate::RollMode::Normal
    );
}

#[test]
fn topple_targets_the_selected_added_opponent_and_replays_its_save() {
    let mut engine = weapon_strike_engine(5, 739, false);
    let target = add_adjacent_opponent(&mut engine);
    configure_topple(&mut engine, true);
    let constitution = ContentId::new("core.ability.constitution").unwrap();
    engine
        .state
        .combat
        .as_mut()
        .unwrap()
        .setup
        .additional_opponents[0]
        .saving_throw_modifiers
        .insert(constitution, -20);
    assert!(engine.duel_weapon_strike_targets().contains(&target));
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::WeaponStrike,
        target,
    });

    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatWeaponMasteryToppleResolved {
                target: Some(recorded_target),
                success: false,
                condition: Some(condition),
                ..
            } if *recorded_target == target && condition.target == target
        )),
        "events: {events:#?}"
    );
    let mut replayed = before;
    replay_targeted_mastery(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|condition| condition.target == target
                && condition.condition == ContentId::new("test.condition.prone").unwrap())
    );
    assert!(
        !engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .conditions
            .iter()
            .any(|condition| condition.target == CombatTarget::Enemy
                && condition.condition == ContentId::new("test.condition.prone").unwrap())
    );
}

#[test]
fn push_moves_the_selected_added_opponent_and_replays_its_position() {
    let mut engine = weapon_strike_engine(5, 42, false);
    let target = add_adjacent_opponent(&mut engine);
    configure_push(&mut engine, true, Some(crate::CreatureSize::Medium));
    assert!(engine.duel_weapon_strike_targets().contains(&target));
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::WeaponStrike,
        target,
    });

    assert!(
        events.iter().any(|event| matches!(
            event,
            GameEvent::CombatWeaponMasteryPushApplied {
                target: Some(recorded_target),
                previous_distance_feet: 5,
                pushed_feet: 10,
                current_distance_feet: 15,
                ..
            } if *recorded_target == target
        )),
        "events: {events:#?}"
    );
    let combat = engine.state().combat.as_ref().unwrap();
    let opponent = &combat.setup.additional_opponents[0];
    assert_eq!(opponent.targeting.distance_feet, 15);
    assert_eq!(opponent.position_feet, -15);
    assert_eq!(combat.setup.opponent.unwrap().distance_feet, 5);

    let mut replayed = before;
    replay_targeted_mastery(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
    let serialized = ron::ser::to_string(&replayed).expect("pushed state should save");
    let restored: crate::GameState =
        ron::from_str(&serialized).expect("pushed state should resume");
    assert_eq!(restored.combat, replayed.combat);
}

fn arrange_cleave_neighbors(engine: &mut GameEngine, target: CombatTarget) {
    let CombatTarget::AdditionalOpponent(id) = target else {
        panic!("the Cleave fixture needs a stable additional opponent");
    };
    let combat = engine.state.combat.as_mut().unwrap();
    let definition = combat
        .setup
        .additional_opponents
        .iter_mut()
        .find(|opponent| opponent.id == id)
        .unwrap();
    definition.position_feet = 10;
    definition.targeting.distance_feet = 10;
    combat
        .battlefield
        .as_mut()
        .unwrap()
        .positions
        .insert(crate::BattlefieldActor::AdditionalOpponent(id), 10);
}

#[test]
fn mastered_cleave_offers_a_saved_stable_target_and_resolves_its_extra_attack() {
    let mut engine = weapon_strike_engine(5, 42, false);
    let target = add_adjacent_opponent(&mut engine);
    configure_mastery(&mut engine, true, crate::WeaponMasteryProperty::Cleave, 1);
    arrange_cleave_neighbors(&mut engine, target);
    let before = engine.state().clone();

    assert!(engine.duel_weapon_strike_targets().contains(&target));
    let strike_events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    assert!(strike_events.iter().any(|event| matches!(
        event,
        GameEvent::CombatCleaveAttackOffered {
            source_target: CombatTarget::Enemy,
            slot: crate::EquipmentSlot::Weapon,
            ..
        }
    )));
    assert_eq!(engine.duel_cleave_attack_targets(), vec![target]);
    assert_eq!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_cleave_attack
            .as_ref()
            .unwrap()
            .source_target,
        CombatTarget::Enemy
    );

    let saved = ron::ser::to_string(engine.state()).expect("the pending Cleave choice saves");
    let restored: crate::GameState =
        ron::from_str(&saved).expect("the pending Cleave choice resumes");
    assert_eq!(restored.combat, engine.state().combat);
    let mut replayed = before;
    replay_targeted_mastery(&engine, &mut replayed, &strike_events);
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);

    let target_hp_before =
        engine.state().combat.as_ref().unwrap().additional_opponents[0].hit_points;
    let cleave_events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::CleaveExtraAttack,
        target,
    });
    assert!(cleave_events.iter().any(|event| matches!(
        event,
        GameEvent::CombatCleaveAttackStarted {
            source_target: CombatTarget::Enemy,
            target: recorded_target,
            slot: crate::EquipmentSlot::Weapon,
            ..
        } if *recorded_target == target
    )));
    assert!(cleave_events.iter().any(|event| matches!(
        event,
        GameEvent::CombatAttackResolved {
            attacker: crate::CombatActor::Player,
            target: Some(recorded_target),
            hit: true,
            ..
        } if *recorded_target == target
    )));
    let target_hp_after =
        engine.state().combat.as_ref().unwrap().additional_opponents[0].hit_points;
    assert!(target_hp_after < target_hp_before);
    assert_eq!(
        engine.state().combat.as_ref().unwrap().cleave_used_round,
        Some(1)
    );

    let mut replayed = restored;
    replay_targeted_mastery(&engine, &mut replayed, &cleave_events);
    assert_eq!(replayed.combat, engine.state().combat);
    assert_eq!(replayed.rng_counter, engine.state().rng_counter);
}

#[test]
fn cleave_damage_omits_a_positive_ability_modifier_and_keeps_a_negative_one() {
    for (strength, seed, expected_modifier) in [(14, 42, 0), (8, 42, -1)] {
        let mut engine = weapon_strike_engine(5, seed, false);
        let target = add_adjacent_opponent(&mut engine);
        configure_mastery(&mut engine, true, crate::WeaponMasteryProperty::Cleave, 1);
        arrange_cleave_neighbors(&mut engine, target);
        engine
            .state
            .character
            .as_mut()
            .unwrap()
            .abilities
            .insert(ContentId::new("core.ability.strength").unwrap(), strength);
        engine
            .state
            .player_character
            .as_mut()
            .unwrap()
            .abilities
            .strength = u8::try_from(strength).unwrap();
        let strike_events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::WeaponStrike,
        });
        assert!(
            strike_events
                .iter()
                .any(|event| matches!(event, GameEvent::CombatCleaveAttackOffered { .. }))
        );

        let extra_events = engine.dispatch(GameCommand::CombatActionAtTarget {
            action: CombatAction::CleaveExtraAttack,
            target,
        });
        let damage_roll = extra_events.iter().find_map(|event| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some(roll)
            }
            _ => None,
        });
        assert_eq!(
            damage_roll.map(|roll| roll.request.modifier),
            Some(expected_modifier),
            "Strength {strength} should produce Cleave damage modifier {expected_modifier}"
        );
    }
}

#[test]
fn cleave_requires_a_distinct_target_within_five_feet_of_the_hit_target() {
    let mut engine = weapon_strike_engine(5, 42, false);
    let target = add_adjacent_opponent(&mut engine);
    configure_mastery(&mut engine, true, crate::WeaponMasteryProperty::Cleave, 1);
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(engine.duel_weapon_strike_targets().contains(&target));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatCleaveAttackOffered { .. }))
    );
    assert!(
        engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .pending_cleave_attack
            .is_none()
    );
}

#[test]
fn push_moves_a_crossed_opponent_away_from_the_saved_player_position() {
    let mut engine = weapon_strike_engine(5, 749, false);
    let target = add_adjacent_opponent(&mut engine);
    configure_push(&mut engine, true, Some(crate::CreatureSize::Medium));
    let combat = engine.state.combat.as_mut().unwrap();
    combat
        .battlefield
        .as_mut()
        .unwrap()
        .positions
        .insert(crate::BattlefieldActor::Player, -10);
    let before = engine.state().clone();

    let events = engine.dispatch(GameCommand::CombatActionAtTarget {
        action: CombatAction::WeaponStrike,
        target,
    });

    let combat = engine.state().combat.as_ref().unwrap();
    let opponent = &combat.setup.additional_opponents[0];
    assert_eq!(opponent.targeting.distance_feet, 15);
    assert_eq!(opponent.position_feet, 15);
    assert_eq!(
        combat.battlefield.as_ref().unwrap().positions
            [&crate::BattlefieldActor::AdditionalOpponent(crate::OpponentId(73))],
        5
    );
    let mut replayed = before;
    replay_targeted_mastery(&engine, &mut replayed, &events);
    assert_eq!(replayed.combat, engine.state().combat);
}
