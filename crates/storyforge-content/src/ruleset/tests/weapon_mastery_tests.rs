use storyforge_core::{CharacterChoiceKind, ContentId, RuleValue, WeaponMasteryProperty};

use super::{load_ruleset, validate_ruleset};

#[test]
fn fighter_2024_weapon_mastery_progression_is_typed_and_stays_gated() {
    let ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    let catalog = &ruleset.catalog;
    let category = catalog
        .creation_categories
        .iter()
        .find(|category| category.id.as_str() == "srd2024.category.weapon-mastery")
        .unwrap();
    assert_eq!(category.kind, CharacterChoiceKind::WeaponMastery);
    assert_eq!(category.maximum, 6);
    assert_eq!(category.options.len(), 10);

    let fighter = catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id.as_str() == "srd2024.class.fighter")
        .unwrap();
    for (level, count) in [(1, 3), (4, 1), (10, 1), (16, 1)] {
        let grant = fighter
            .progression_at(level)
            .unwrap()
            .feature_choices
            .iter()
            .find(|grant| grant.category == category.id)
            .unwrap();
        assert_eq!((grant.minimum, grant.maximum), (count, count));
    }
    assert!(
        catalog
            .multiclass_entries
            .iter()
            .all(|entry| entry.class_id.as_str() != "srd2024.class.fighter")
    );

    let greatsword = catalog
        .items
        .iter()
        .find(|item| item.id.as_str() == "srd2024.item.greatsword")
        .unwrap();
    assert_eq!(
        greatsword.weapon_profile.as_ref().unwrap().mastery,
        Some(WeaponMasteryProperty::Graze)
    );

    let greatclub = catalog
        .items
        .iter()
        .find(|item| item.id.as_str() == "srd2024.item.greatclub")
        .unwrap();
    assert_eq!(
        greatclub.weapon_profile.as_ref().unwrap().mastery,
        Some(WeaponMasteryProperty::Push)
    );
    let sickle = catalog
        .items
        .iter()
        .find(|item| item.id.as_str() == "srd2024.item.sickle")
        .unwrap();
    let sickle_profile = sickle.weapon_profile.as_ref().unwrap();
    assert_eq!(sickle_profile.mastery, Some(WeaponMasteryProperty::Nick));
    assert!(sickle_profile.light);

    // Package A grants both weapons, so their source-defined masteries must
    // remain selectable through the same typed weapon reference as runtime combat.
    for (option_id, item_id, expected_property) in [
        (
            "srd2024.option.mastery-flail",
            "srd2024.item.flail",
            WeaponMasteryProperty::Sap,
        ),
        (
            "srd2024.option.mastery-javelin",
            "srd2024.item.javelin",
            WeaponMasteryProperty::Slow,
        ),
    ] {
        let option = catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == option_id)
            .unwrap();
        assert_eq!(
            option.values.get("weapon"),
            Some(&RuleValue::Id(ContentId::new(item_id).unwrap()))
        );
        let item = catalog
            .items
            .iter()
            .find(|item| item.id.as_str() == item_id)
            .unwrap();
        assert_eq!(
            item.weapon_profile.as_ref().unwrap().mastery,
            Some(expected_property)
        );
    }
}

#[test]
fn nick_mastery_requires_a_light_melee_weapon() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    let sickle = ruleset
        .catalog
        .items
        .iter_mut()
        .find(|item| item.id.as_str() == "srd2024.item.sickle")
        .unwrap();
    sickle.weapon_profile.as_mut().unwrap().light = false;

    assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
        diagnostic.code == "ruleset.weapon-mastery-nick-requires-light-melee"
    }));
}

#[test]
fn weapon_mastery_choice_rejects_an_item_without_a_mastery_property() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    let item_id = ContentId::new("srd2024.item.leather-armor").unwrap();
    let option = ruleset
        .catalog
        .options
        .iter_mut()
        .find(|option| option.id.as_str() == "srd2024.option.mastery-greatsword")
        .unwrap();
    option
        .values
        .insert("weapon".to_owned(), RuleValue::Id(item_id));

    assert!(
        validate_ruleset(&ruleset)
            .iter()
            .any(|diagnostic| { diagnostic.code == "ruleset.invalid-weapon-mastery-option" })
    );
}

#[test]
fn sap_mastery_requires_a_condition_for_the_target_next_attack() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    ruleset.catalog.conditions.retain(|condition| {
        !condition
            .tags
            .contains(&storyforge_core::ConditionTag::DisadvantageOnNextAttack)
    });

    assert!(
        validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.weapon-mastery-sap-condition-missing"
        })
    );
}

#[test]
fn slow_mastery_requires_its_ten_foot_speed_reduction_condition() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    ruleset.catalog.conditions.retain(|condition| {
        condition.title != "Slow"
            || condition.movement_restriction
                != Some(storyforge_core::MovementRestriction::ReducedBy(10))
    });

    assert!(
        validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.weapon-mastery-slow-condition-missing"
        })
    );
}

#[test]
fn vex_mastery_requires_an_advantage_on_next_attack_condition() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    ruleset.catalog.conditions.retain(|condition| {
        !condition
            .tags
            .contains(&storyforge_core::ConditionTag::AdvantageOnNextAttack)
    });

    assert!(
        validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.weapon-mastery-vex-condition-missing"
        })
    );
}

#[test]
fn topple_mastery_requires_a_typed_prone_condition() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    ruleset.catalog.conditions.retain(|condition| {
        !condition
            .tags
            .contains(&storyforge_core::ConditionTag::Prone)
    });

    assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
        diagnostic.code == "ruleset.weapon-mastery-topple-condition-missing"
    }));
}
