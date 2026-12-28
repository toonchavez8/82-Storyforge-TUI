//! Source-backed thrown weapon catalog and invalid range checks.

use storyforge_core::{CharacterChoiceKind, ThrownWeaponRange};

use super::{load_ruleset, validate_ruleset};

#[test]
fn srd_2014_ruleset_offers_javelin_and_handaxe_with_typed_ranges() {
    let ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2014-srd")).unwrap();
    assert!(validate_ruleset(&ruleset).is_empty());

    let category = ruleset
        .catalog
        .creation_categories
        .iter()
        .find(|category| category.id.as_str() == "srd2014.category.fighter-thrown-weapon")
        .unwrap();
    assert_eq!(category.kind, CharacterChoiceKind::Equipment);
    assert_eq!(category.minimum, 0);
    assert_eq!(category.maximum, 1);
    assert_eq!(category.options.len(), 2);

    for (item_id, expected) in [
        (
            "srd2014.item.javelin",
            ThrownWeaponRange {
                normal_feet: 30,
                long_feet: 120,
            },
        ),
        (
            "srd2014.item.handaxe",
            ThrownWeaponRange {
                normal_feet: 20,
                long_feet: 60,
            },
        ),
    ] {
        let profile = ruleset
            .catalog
            .items
            .iter()
            .find(|item| item.id.as_str() == item_id)
            .and_then(|item| item.weapon_profile.as_ref())
            .unwrap();
        assert_eq!(profile.thrown_range, Some(expected), "{item_id}");
    }
}

#[test]
fn weapon_validation_rejects_an_invalid_thrown_range() {
    let mut ruleset = load_ruleset(&super::ruleset_path("dnd-5e-2014-srd")).unwrap();
    let javelin = ruleset
        .catalog
        .items
        .iter_mut()
        .find(|item| item.id.as_str() == "srd2014.item.javelin")
        .unwrap();
    javelin.weapon_profile.as_mut().unwrap().thrown_range = Some(ThrownWeaponRange {
        normal_feet: 121,
        long_feet: 120,
    });

    assert!(
        validate_ruleset(&ruleset)
            .iter()
            .any(|diagnostic| { diagnostic.code == "ruleset.invalid-item-weapon-profile" })
    );
}
