use super::{
    AtomicEffect, ContentId, DiceGroup, FeatureDefinition, GameCommand, GameEngine, GameEvent,
    LootRules, apply_events_with_magic_rules, weapon_strike_engine,
};
use crate::CombatAction;

fn fighting_style_engine(seed: u64, active: bool, tagged: bool, two_handed: bool) -> GameEngine {
    let mut engine = weapon_strike_engine(5, seed, false);
    let tag = ContentId::new("test.item-tag.two-handed-melee").unwrap();
    let feature = ContentId::new("test.feature.great-weapon-fighting").unwrap();
    let item = engine.ruleset_catalog.items.last_mut().unwrap();
    if tagged {
        item.tags.insert(tag.clone());
    }
    let profile = item.weapon_profile.as_mut().unwrap();
    profile.two_handed = two_handed;
    profile.damage_dice = vec![DiceGroup { count: 2, sides: 6 }];
    engine.ruleset_catalog.features.push(FeatureDefinition {
        id: feature.clone(),
        title: "Great Weapon Fighting".into(),
        description: String::new(),
        prerequisites: Vec::new(),
        effects: vec![AtomicEffect::MinimumWeaponDamageDieWhileEquipped {
            item_tag: tag,
            minimum: 3,
        }],
    });
    if active {
        engine
            .state
            .character
            .as_mut()
            .unwrap()
            .features
            .insert(feature);
    }
    engine.state.combat.as_mut().unwrap().enemy_hp = 200;
    engine
}

#[test]
fn minimum_requires_an_active_feature_and_qualifying_weapon() {
    for (active, tagged, two_handed, expected) in [
        (false, true, true, None),
        (true, false, true, None),
        (true, true, false, None),
        (true, true, true, Some(3)),
    ] {
        let engine = fighting_style_engine(42, active, tagged, two_handed);
        assert_eq!(
            super::super::weapon_damage_floor(
                &engine.state,
                &engine.ruleset_catalog,
                crate::EquipmentSlot::Weapon,
                false,
            ),
            expected
        );
    }
    let mut engine = fighting_style_engine(42, true, true, true);
    engine
        .ruleset_catalog
        .items
        .last_mut()
        .unwrap()
        .weapon_profile
        .as_mut()
        .unwrap()
        .normal_range_feet = Some(150);
    assert_eq!(
        super::super::weapon_damage_floor(
            &engine.state,
            &engine.ruleset_catalog,
            crate::EquipmentSlot::Weapon,
            false,
        ),
        None
    );
}

fn versatile_fighting_style_engine(seed: u64) -> GameEngine {
    let mut engine = fighting_style_engine(seed, true, true, false);
    let profile = engine
        .ruleset_catalog
        .items
        .last_mut()
        .unwrap()
        .weapon_profile
        .as_mut()
        .unwrap();
    profile.damage_dice = vec![DiceGroup { count: 1, sides: 8 }];
    profile.versatile_damage_dice = Some(vec![DiceGroup {
        count: 1,
        sides: 10,
    }]);
    engine
}

fn low_die_reroll_engine(seed: u64) -> GameEngine {
    let mut engine = weapon_strike_engine(5, seed, false);
    let tag = ContentId::new("test.item-tag.two-handed-melee").unwrap();
    let feature = ContentId::new("test.feature.great-weapon-rerolls").unwrap();
    let item = engine.ruleset_catalog.items.last_mut().unwrap();
    item.tags.insert(tag.clone());
    item.weapon_profile.as_mut().unwrap().damage_dice = vec![DiceGroup { count: 2, sides: 6 }];
    engine.ruleset_catalog.features.push(FeatureDefinition {
        id: feature.clone(),
        title: "Great Weapon Fighting".into(),
        description: String::new(),
        prerequisites: Vec::new(),
        effects: vec![AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped {
            item_tag: tag,
            maximum: 2,
        }],
    });
    engine
        .state
        .character
        .as_mut()
        .unwrap()
        .features
        .insert(feature);
    engine.state.combat.as_mut().unwrap().enemy_hp = 200;
    engine
}

#[test]
fn selected_low_damage_reroll_preview_and_replay_match_the_chosen_die() {
    let (mut engine, before_preview, preview, damage_roll, selected_die) = (0..500)
        .find_map(|seed| {
            let engine = low_die_reroll_engine(seed);
            let before_preview = engine.state().clone();
            let preview = engine.preview_weapon_strike(None);
            assert_eq!(engine.state(), &before_preview);
            let damage_roll = preview.iter().find_map(|event| match event {
                GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                    Some(roll.clone())
                }
                _ => None,
            })?;
            let selected_die = damage_roll
                .dice
                .iter()
                .position(|die| die.kept && die.value <= 2)?;
            Some((engine, before_preview, preview, damage_roll, selected_die))
        })
        .expect("the seed range should include a hit with a low damage die");
    let before = before_preview;

    let mut die_mask = [0; 4];
    die_mask[selected_die / 64] |= 1_u64 << (selected_die % 64);
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeRerollSelectedLowDamage { die_mask },
    });
    let resolved_damage = events
        .iter()
        .find_map(|event| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some(roll)
            }
            _ => None,
        })
        .expect("the selected attack should retain its previewed damage roll");
    assert_eq!(resolved_damage, &damage_roll);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                GameEvent::DiceRolled { roll }
                    if roll.request.label == "Weapon damage reroll"
            ))
            .count(),
        1
    );
    assert!(preview.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage"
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
fn selected_low_damage_reroll_rejects_an_ineligible_die_without_spending_randomness() {
    let (mut engine, ineligible_die) = (0..500)
        .find_map(|seed| {
            let engine = low_die_reroll_engine(seed);
            let damage_roll = engine
                .preview_weapon_strike(None)
                .into_iter()
                .find_map(|event| match event {
                    GameEvent::DiceRolled { roll }
                        if roll.request.label == "Weapon strike damage" =>
                    {
                        Some(*roll)
                    }
                    _ => None,
                })?;
            let ineligible_die = damage_roll
                .dice
                .iter()
                .position(|die| die.kept && die.value > 2)?;
            Some((engine, ineligible_die))
        })
        .expect("the seed range should include a hit with an ineligible damage die");
    let before = engine.state().clone();
    let mut die_mask = [0; 4];
    die_mask[ineligible_die / 64] |= 1_u64 << (ineligible_die % 64);
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeRerollSelectedLowDamage { die_mask },
    });
    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, before.combat);
    assert_eq!(engine.state().rng_counter, before.rng_counter);
}

#[test]
fn versatile_two_handed_damage_uses_alternate_dice_applies_fighting_style_and_replays() {
    let mut normal = false;
    let mut critical = false;
    for seed in 0..500 {
        let mut engine = versatile_fighting_style_engine(seed);
        assert!(engine.duel_versatile_weapon_strike_available());
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::WeaponStrikeVersatileTwoHanded,
        });
        let Some(roll) = events.iter().find_map(|event| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some(roll)
            }
            _ => None,
        }) else {
            continue;
        };
        assert!(roll.dice.iter().all(|die| die.sides == 10));
        if !roll.dice.iter().any(|die| die.value < 3) {
            continue;
        }
        let expected = roll.total
            + roll
                .dice
                .iter()
                .map(|die| i16::from(3_u8.saturating_sub(die.value)))
                .sum::<i16>();
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::CombatDamageApplied { damage_adjustment: Some(adjustment), .. }
                if adjustment.rolled_damage == i32::from(expected.max(0))
        )));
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
        let mut forged = events.clone();
        for event in &mut forged {
            if let GameEvent::CombatDamageApplied {
                damage_adjustment: Some(adjustment),
                ..
            } = event
            {
                adjustment.rolled_damage -= 1;
            }
        }
        let mut rejected = before.clone();
        apply_events_with_magic_rules(
            &mut rejected,
            &forged,
            &engine.inventory_rules,
            &LootRules::default(),
            &engine.ruleset_catalog,
            &engine.magic_rules,
        );
        assert_ne!(rejected.combat, engine.state().combat);
        let mut forged_grip = events.clone();
        if let Some(GameEvent::CombatActionDeclared { action }) = forged_grip.first_mut() {
            *action = CombatAction::WeaponStrike;
        }
        let mut rejected_grip = before.clone();
        apply_events_with_magic_rules(
            &mut rejected_grip,
            &forged_grip,
            &engine.inventory_rules,
            &LootRules::default(),
            &engine.ruleset_catalog,
            &engine.magic_rules,
        );
        assert_eq!(rejected_grip.combat, before.combat);
        normal |= roll.dice.len() == 1;
        critical |= roll.dice.len() == 2;
        if normal && critical {
            break;
        }
    }
    assert!(normal && critical);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the hand-occupancy rejection cases share one equipped fixture"
)]
fn versatile_weapon_keeps_one_handed_die_and_rejects_an_occupied_second_hand() {
    let mut engine = versatile_fighting_style_engine(42);
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let roll = events.iter().find_map(|event| match event {
        GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
            Some(roll)
        }
        _ => None,
    });
    assert!(roll.is_some_and(|roll| roll.request.dice == [DiceGroup { count: 1, sides: 8 }]));

    let mut shield = engine.ruleset_catalog.items.last().unwrap().clone();
    let shield_id = ContentId::new("test.item.versatile-shield").unwrap();
    engine.state.inventory.ensure_capacity(2);
    shield.id = shield_id.clone();
    shield.weapon_profile = None;
    shield.inventory.as_mut().unwrap().equipment_slot = Some(crate::EquipmentSlot::Shield);
    engine
        .inventory_rules
        .insert(shield_id.clone(), shield.inventory.clone().unwrap())
        .unwrap();
    engine.ruleset_catalog.items.push(shield);
    let shield_instance = engine
        .state
        .inventory
        .add_unique_item(
            shield_id,
            None,
            crate::ItemQuality::Standard,
            None,
            &engine.inventory_rules,
        )
        .unwrap();
    engine
        .state
        .equipment
        .equip(
            &engine.state.inventory,
            shield_instance,
            &engine.inventory_rules,
        )
        .unwrap();
    assert!(!engine.duel_versatile_weapon_strike_available());
    let before = engine.state().clone();
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeVersatileTwoHanded,
    });
    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, before.combat);
    assert_eq!(engine.state().rng_counter, before.rng_counter);

    engine.state.equipment.unequip(shield_instance).unwrap();
    let main_id = engine
        .state
        .equipment
        .equipped_in(crate::EquipmentSlot::Weapon)
        .unwrap();
    let main_definition = engine.state.inventory.unique_items()[&main_id]
        .definition_id
        .clone();
    let offhand_id = ContentId::new("test.item.versatile-offhand").unwrap();
    let main_item = engine
        .ruleset_catalog
        .items
        .iter_mut()
        .find(|item| item.id == main_definition)
        .unwrap();
    main_item.weapon_profile.as_mut().unwrap().light = true;
    let mut offhand = main_item.clone();
    offhand.id = offhand_id.clone();
    let offhand_rules = offhand.inventory.clone().unwrap();
    engine
        .inventory_rules
        .insert(offhand_id.clone(), offhand_rules)
        .unwrap();
    engine
        .inventory_rules
        .set_offhand_eligible(main_definition.clone())
        .unwrap();
    engine
        .inventory_rules
        .set_offhand_eligible(offhand_id.clone())
        .unwrap();
    engine.ruleset_catalog.items.push(offhand);
    engine.state.inventory.ensure_capacity(3);
    let offhand_instance = engine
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
        .equip_offhand_with_character(
            &engine.state.inventory,
            offhand_instance,
            &engine.inventory_rules,
            None,
        )
        .unwrap();
    assert!(!engine.duel_versatile_weapon_strike_available());
    let before_offhand_rejection = engine.state().clone();
    let events = engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeVersatileTwoHanded,
    });
    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().combat, before_offhand_rejection.combat);
    assert_eq!(
        engine.state().rng_counter,
        before_offhand_rejection.rng_counter
    );
}

#[test]
fn minimum_applies_to_normal_and_critical_damage_and_replays() {
    let mut normal = false;
    let mut critical = false;
    for seed in 0..500 {
        let mut engine = fighting_style_engine(seed, true, true, true);
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::CombatAction {
            action: CombatAction::WeaponStrike,
        });
        let Some(roll) = events.iter().find_map(|event| match event {
            GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike damage" => {
                Some(roll)
            }
            _ => None,
        }) else {
            continue;
        };
        if !roll.dice.iter().any(|die| die.value < 3) {
            continue;
        }
        let expected = roll.total
            + roll
                .dice
                .iter()
                .map(|die| i16::from(3_u8.saturating_sub(die.value)))
                .sum::<i16>();
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::CombatDamageApplied { damage_adjustment: Some(adjustment), .. }
                if adjustment.rolled_damage == i32::from(expected.max(0))
        )));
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
        let mut forged = events.clone();
        for event in &mut forged {
            if let GameEvent::CombatDamageApplied {
                damage_adjustment: Some(adjustment),
                ..
            } = event
            {
                adjustment.rolled_damage -= 1;
            }
        }
        let mut rejected = before.clone();
        apply_events_with_magic_rules(
            &mut rejected,
            &forged,
            &engine.inventory_rules,
            &LootRules::default(),
            &engine.ruleset_catalog,
            &engine.magic_rules,
        );
        assert_ne!(rejected.combat, engine.state().combat);
        normal |= roll.dice.len() == 2;
        critical |= roll.dice.len() == 4;
        if normal && critical {
            break;
        }
    }
    assert!(normal && critical);
}
