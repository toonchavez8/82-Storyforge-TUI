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
        ),
        None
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
        let mut rejected = before;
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
