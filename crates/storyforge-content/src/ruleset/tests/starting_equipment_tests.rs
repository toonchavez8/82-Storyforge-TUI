use storyforge_core::{AtomicEffect, Money};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd_2024_fighter_creation_has_all_three_equipment_packages() {
    let ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    assert!(validate_ruleset(&ruleset).is_empty());

    let class_category = ruleset
        .catalog
        .creation_categories
        .iter()
        .find(|category| category.id.as_str() == "srd2024.category.class")
        .unwrap();
    assert!(
        class_category
            .options
            .iter()
            .any(|option| option.as_str() == "srd2024.class.fighter")
    );

    let equipment = ruleset
        .catalog
        .creation_categories
        .iter()
        .find(|category| category.id.as_str() == "srd2024.category.fighter-equipment")
        .unwrap();
    assert_eq!(equipment.minimum, 1);
    assert_eq!(equipment.maximum, 1);
    assert_eq!(equipment.options.len(), 3);
    let mastery = ruleset
        .catalog
        .creation_categories
        .iter()
        .find(|category| category.id.as_str() == "srd2024.category.weapon-mastery")
        .unwrap();
    assert_eq!(mastery.creation_minimum, Some(3));
    assert_eq!(mastery.creation_maximum, Some(3));

    for (option_id, starting_gp) in [
        ("srd2024.option.fighter-equipment-a", 4),
        ("srd2024.option.fighter-equipment-b", 11),
        ("srd2024.option.fighter-equipment-c", 155),
    ] {
        let option = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == option_id)
            .unwrap();
        let money_grants = option
            .effects
            .iter()
            .filter_map(|effect| match effect {
                AtomicEffect::GrantStartingMoney(amount) => Some(amount.minor_units()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(money_grants, [starting_gp]);
        assert_eq!(
            option
                .effects
                .iter()
                .filter(|effect| matches!(effect, AtomicEffect::GrantItem(_)))
                .count(),
            match option_id {
                "srd2024.option.fighter-equipment-a" => 12,
                "srd2024.option.fighter-equipment-b" => 7,
                _ => 0,
            }
        );
    }
}

#[test]
fn starting_currency_is_rejected_on_passive_features() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    ruleset.catalog.features[0]
        .effects
        .push(AtomicEffect::GrantStartingMoney(Money::new(1).unwrap()));

    assert!(
        validate_ruleset(&ruleset)
            .iter()
            .any(|diagnostic| { diagnostic.code == "ruleset.starting-money-on-feature" })
    );
}

#[test]
fn creation_maximum_cannot_exceed_the_progression_limit() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2024-srd")).unwrap();
    let mastery = ruleset
        .catalog
        .creation_categories
        .iter_mut()
        .find(|category| category.id.as_str() == "srd2024.category.weapon-mastery")
        .unwrap();
    mastery.creation_maximum = Some(7);

    assert!(
        validate_ruleset(&ruleset)
            .iter()
            .any(|diagnostic| diagnostic.code == "ruleset.invalid-creation-maximum")
    );
}
