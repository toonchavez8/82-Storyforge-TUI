use super::{
    AtomicEffect, CharacterAggregate, CharacterChoiceKind, CharacterOptionDefinition,
    ClassDefinition, ClassLevel, ClassMagicProfile, ClassMagicProgression, ContentId,
    CreationCategoryDefinition, FeatureDefinition, GameCommand, GameEngine, GameEvent, GameState,
    InventoryRules, LevelUpChoiceGrant, LevelUpSelection, LootRules, RulesetCatalog,
    SpellPreparation, apply_events_with_magic_rules,
};

#[expect(
    clippy::too_many_lines,
    reason = "the small test ruleset keeps the replacement and replay contract together"
)]
fn fighter_style_replacement_fixture() -> (GameState, RulesetCatalog, LevelUpSelection) {
    let id = |value| ContentId::new(value).unwrap();
    let class_id = id("test.class.fighter");
    let category_id = id("test.category.fighting-style");
    let previous_option_id = id("test.option.style-defense");
    let replacement_option_id = id("test.option.style-archery");
    let previous_feature_id = id("test.feature.style-defense");
    let replacement_feature_id = id("test.feature.style-archery");
    let category = CreationCategoryDefinition {
        deferred_recipe_choice: false,
        creation_minimum: None,
        creation_maximum: None,
        deferred_feature_choice: true,
        prerequisites: Vec::new(),
        id: category_id.clone(),
        title: "Fighting Style".to_owned(),
        kind: CharacterChoiceKind::Custom,
        minimum: 0,
        maximum: 1,
        options: vec![previous_option_id.clone(), replacement_option_id.clone()],
    };
    let options = vec![
        CharacterOptionDefinition {
            id: previous_option_id.clone(),
            category: category_id.clone(),
            title: "Defense".to_owned(),
            description: "Armor training style.".to_owned(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
            features: vec![previous_feature_id.clone()],
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        },
        CharacterOptionDefinition {
            id: replacement_option_id.clone(),
            category: category_id.clone(),
            title: "Archery".to_owned(),
            description: "Ranged weapon style.".to_owned(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: Vec::new(),
            features: vec![replacement_feature_id.clone()],
            values: std::collections::BTreeMap::new(),
            metamagic: None,
        },
    ];
    let profile = ClassMagicProfile {
        class_id: class_id.clone(),
        maximum_spell_level: 0,
        preparation: SpellPreparation::KnownSpells,
        preparation_capacity: None,
        allow_cantrip_replacements: false,
        allow_cantrip_exchange_on_long_rest: false,
        short_rest_slot_recovery: None,
        short_rest_prepared_exchange_minimum_level: None,
        metamagic_category: None,
        flexible_casting: None,
        fierce_spell: None,
        resistant_spell: None,
        spell_grants: Vec::new(),
        class_progression: vec![
            ClassMagicProgression {
                class_level: 1,
                proficiency_bonus: 2,
                cantrips_known: 0,
                spells_known: 0,
                slot_maxima: [0; 9],
                sorcery_points: 0,
                metamagic_options: 0,
                spell_replacements_on_level_up: 0,
                feature_grants: Vec::new(),
                feature_choices: Vec::new(),
            },
            ClassMagicProgression {
                class_level: 2,
                proficiency_bonus: 2,
                cantrips_known: 0,
                spells_known: 0,
                slot_maxima: [0; 9],
                sorcery_points: 0,
                metamagic_options: 0,
                spell_replacements_on_level_up: 0,
                feature_grants: Vec::new(),
                feature_choices: vec![LevelUpChoiceGrant {
                    category: category_id.clone(),
                    prerequisites: Vec::new(),
                    required_when: None,
                    minimum: 0,
                    maximum: 1,
                    replace_existing: true,
                    spell_level: None,
                }],
            },
        ],
        slot_progression: Vec::new(),
    };
    let ruleset = RulesetCatalog {
        classes: vec![ClassDefinition {
            id: class_id.clone(),
            title: "Fighter".to_owned(),
            hit_die: 10,
            hit_point_ability: None,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        }],
        magic_profiles: vec![profile],
        creation_categories: vec![category],
        options,
        features: vec![
            FeatureDefinition {
                id: previous_feature_id.clone(),
                title: "Defense".to_owned(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![AtomicEffect::ArmorClassBonusWhileEquipped {
                    item_tag: id("test.item-tag.armor"),
                    bonus: 1,
                }],
            },
            FeatureDefinition {
                id: replacement_feature_id,
                title: "Archery".to_owned(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![AtomicEffect::WeaponAttackBonusWhileEquipped {
                    item_tag: id("test.item-tag.ranged-weapon"),
                    bonus: 2,
                }],
            },
        ],
        ..RulesetCatalog::default()
    };
    let mut character = CharacterAggregate::new(id("test.ruleset"), "test-fingerprint".into());
    character.classes.push(ClassLevel {
        class_id: class_id.clone(),
        level: 1,
        hit_die: 10,
    });
    character
        .selections
        .insert(category_id.clone(), vec![previous_option_id.clone()]);
    character.features.insert(previous_feature_id.clone());
    character.provenance.insert(
        previous_option_id.as_str().to_owned(),
        vec![previous_option_id.clone()],
    );
    character.provenance.insert(
        previous_feature_id.as_str().to_owned(),
        vec![previous_feature_id, previous_option_id],
    );
    let mut state = GameState::new(id("test.scene.start"));
    state.character = Some(character);
    let selection = LevelUpSelection {
        class_id,
        roll_hit_points: false,
        new_cantrips: Vec::new(),
        new_spells: Vec::new(),
        replacements: Vec::new(),
        new_metamagic: Vec::new(),
        new_feature_choices: std::collections::BTreeMap::from([(
            category_id,
            vec![replacement_option_id],
        )]),
    };
    (state, ruleset, selection)
}

#[test]
fn fighter_style_replacement_removes_the_old_feature_and_replays() {
    let (state, ruleset, selection) = fighter_style_replacement_fixture();
    let before = state.clone();
    let mut engine =
        GameEngine::new_with_ruleset(state, 42, InventoryRules::default(), ruleset.clone());

    let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection.clone())));

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CharacterLeveledUp {
            previous_level: 1,
            current_level: 2,
            ..
        }]
    ));
    let character = engine.state().character.as_ref().unwrap();
    let category = &selection.new_feature_choices.keys().next().unwrap();
    assert_eq!(
        character.selections[category],
        selection.new_feature_choices[category]
    );
    assert!(
        !character
            .features
            .contains(&ContentId::new("test.feature.style-defense").unwrap())
    );
    assert!(
        character
            .features
            .contains(&ContentId::new("test.feature.style-archery").unwrap())
    );

    let mut replayed = before;
    apply_events_with_magic_rules(
        &mut replayed,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        &ruleset,
        &crate::MagicRules::default(),
    );
    assert_eq!(replayed.character, engine.state().character);
}

#[test]
fn fighter_style_replacement_rejects_the_current_choice_without_mutation() {
    let (state, ruleset, mut selection) = fighter_style_replacement_fixture();
    let category = selection.new_feature_choices.keys().next().unwrap().clone();
    selection.new_feature_choices.insert(
        category,
        vec![ContentId::new("test.option.style-defense").unwrap()],
    );
    let mut engine =
        GameEngine::new_with_ruleset(state.clone(), 42, InventoryRules::default(), ruleset);

    let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CommandRejected { .. }]
    ));
    assert_eq!(engine.state().character, state.character);
    assert_eq!(engine.state().rng_counter, state.rng_counter);
}

#[test]
fn fighter_can_skip_optional_style_replacement() {
    let (state, ruleset, mut selection) = fighter_style_replacement_fixture();
    selection.new_feature_choices.clear();
    let category = ContentId::new("test.category.fighting-style").unwrap();
    let previous_option = ContentId::new("test.option.style-defense").unwrap();
    let previous_feature = ContentId::new("test.feature.style-defense").unwrap();
    let mut engine = GameEngine::new_with_ruleset(state, 42, InventoryRules::default(), ruleset);

    let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CharacterLeveledUp {
            previous_level: 1,
            current_level: 2,
            ..
        }]
    ));
    let character = engine.state().character.as_ref().unwrap();
    assert_eq!(character.selections[&category], vec![previous_option]);
    assert!(character.features.contains(&previous_feature));
}

#[test]
fn fighter_style_replacement_keeps_a_feature_with_another_source() {
    let (mut state, ruleset, selection) = fighter_style_replacement_fixture();
    let previous_feature = ContentId::new("test.feature.style-defense").unwrap();
    let previous_option = ContentId::new("test.option.style-defense").unwrap();
    let other_source = ContentId::new("test.class.other-defense-source").unwrap();
    state
        .character
        .as_mut()
        .unwrap()
        .provenance
        .get_mut(previous_feature.as_str())
        .unwrap()
        .push(other_source.clone());
    let mut engine = GameEngine::new_with_ruleset(state, 42, InventoryRules::default(), ruleset);

    let events = engine.dispatch(GameCommand::LevelUp(Box::new(selection)));

    assert!(matches!(
        events.as_slice(),
        [GameEvent::CharacterLeveledUp { .. }]
    ));
    let character = engine.state().character.as_ref().unwrap();
    assert!(character.features.contains(&previous_feature));
    assert!(!character.provenance[previous_feature.as_str()].contains(&previous_option));
    assert!(character.provenance[previous_feature.as_str()].contains(&other_source));
    assert!(
        character
            .features
            .contains(&ContentId::new("test.feature.style-archery").unwrap())
    );
}
