//! Integration tests for character-creation flow behavior.

use storyforge_core::{
    CastingStyle, CharacterCreationState, ContentId, CreationCatalog, CreationCommand,
    CreationEvent, CreationStage, apply_creation_events, handle_creation_command,
    handle_creation_command_with_catalog,
};

fn id(value: &str) -> ContentId {
    ContentId::new(value).expect("test IDs are valid")
}

#[test]
fn identity_validation_keeps_the_player_on_the_same_stage() {
    let state = CharacterCreationState::new(7);

    let events = handle_creation_command(
        &state,
        &CreationCommand::SetName {
            name: " ".to_owned(),
        },
    );

    assert!(matches!(
        events.as_slice(),
        [CreationEvent::CreationRejected { .. }]
    ));
    assert_eq!(state.stage, CreationStage::Identity);
}

#[test]
fn wand_must_be_from_registered_candidates() {
    let mut state = CharacterCreationState::new(7);
    state.stage = CreationStage::WandShop;
    let wand = id("academy.wand.ash");

    let rejected =
        handle_creation_command(&state, &CreationCommand::ChooseWand { wand: wand.clone() });
    assert!(matches!(
        rejected.as_slice(),
        [CreationEvent::CreationRejected { .. }]
    ));

    let mut registered_state = state;
    let registered = handle_creation_command(
        &registered_state,
        &CreationCommand::RegisterWandCandidates {
            candidates: vec![wand.clone()],
        },
    );
    apply_creation_events(&mut registered_state, &registered);

    let chosen = handle_creation_command(&registered_state, &CreationCommand::ChooseWand { wand });
    assert!(matches!(
        chosen.as_slice(),
        [CreationEvent::WandChosen { .. }]
    ));
}

#[test]
fn back_navigation_does_not_clear_the_draft() {
    let mut state = CharacterCreationState::new(7);

    let name_events = handle_creation_command(
        &state,
        &CreationCommand::SetName {
            name: "Mara Vale".to_owned(),
        },
    );
    apply_creation_events(&mut state, &name_events);

    let pronoun_events = handle_creation_command(
        &state,
        &CreationCommand::SetPronouns {
            pronouns: "she/her".to_owned(),
        },
    );
    apply_creation_events(&mut state, &pronoun_events);

    let advance = handle_creation_command(&state, &CreationCommand::AdvanceStage);
    apply_creation_events(&mut state, &advance);
    assert_eq!(state.stage, CreationStage::Background);

    let back = handle_creation_command(&state, &CreationCommand::GoBack);
    apply_creation_events(&mut state, &back);

    assert_eq!(state.draft.name, "Mara Vale");
    assert_eq!(state.stage, CreationStage::Identity);
}

#[test]
fn casting_styles_choose_different_spellcasting_abilities() {
    assert_ne!(
        CastingStyle::Willpower.casting_ability(),
        CastingStyle::Intellect.casting_ability()
    );
}

#[test]
fn catalog_validation_rejects_unknown_backgrounds() {
    let mut state = CharacterCreationState::new(7);
    state.stage = CreationStage::Background;
    let valid_background = id("academy.background.bookbinder");
    let catalog = CreationCatalog {
        backgrounds: std::slice::from_ref(&valid_background),
        ..CreationCatalog::empty()
    };

    let events = handle_creation_command_with_catalog(
        &state,
        &CreationCommand::ChooseBackground {
            background: id("academy.background.unknown"),
        },
        catalog,
    );

    assert!(matches!(
        events.as_slice(),
        [CreationEvent::CreationRejected { .. }]
    ));
    assert!(state.draft.background.is_none());
}

#[test]
fn constrained_ability_choices_reject_other_scores_and_clear_on_removal() {
    use storyforge_core::{
        AbilityDefinition, AtomicEffect, CharacterOptionDefinition, CreationStepDefinition,
        CreationStepKind,
    };

    let option = id("test.feat.athlete");
    let category = id("test.category.feat");
    let strength = id("core.ability.strength");
    let wisdom = id("core.ability.wisdom");
    let steps = [CreationStepDefinition {
        id: id("test.step.abilities"),
        title: "Abilities".to_owned(),
        description: String::new(),
        kind: CreationStepKind::AbilityAdjustments,
        prerequisites: Vec::new(),
    }];
    let abilities = [strength.clone(), wisdom.clone()].map(|id| AbilityDefinition {
        id,
        title: String::new(),
        abbreviation: String::new(),
        minimum: 3,
        maximum: 20,
    });
    let options = [CharacterOptionDefinition {
        id: option.clone(),
        category: category.clone(),
        title: "Athlete".to_owned(),
        description: String::new(),
        details: Vec::new(),
        prerequisites: Vec::new(),
        effects: vec![AtomicEffect::GrantAbilityChoice {
            amount: 1,
            count: 1,
            maximum: Some(20),
            allowed_abilities: vec![strength.clone()],
        }],
        features: Vec::new(),
        values: std::collections::BTreeMap::new(),
        metamagic: None,
    }];
    let catalog = CreationCatalog {
        steps: &steps,
        abilities: &abilities,
        options: &options,
        ..CreationCatalog::empty()
    };
    let mut state = CharacterCreationState::new(7);
    state.stage = CreationStage::Configured;
    state
        .draft
        .selections
        .insert(category.clone(), vec![option.clone()]);
    let rejected = handle_creation_command_with_catalog(
        &state,
        &CreationCommand::ChooseAbilityAdjustment {
            source: option.clone(),
            ability: wisdom,
        },
        catalog,
    );
    assert!(matches!(
        rejected.as_slice(),
        [CreationEvent::CreationRejected { .. }]
    ));
    assert!(state.draft.ability_adjustments.is_empty());
    let chosen = handle_creation_command_with_catalog(
        &state,
        &CreationCommand::ChooseAbilityAdjustment {
            source: option.clone(),
            ability: strength.clone(),
        },
        catalog,
    );
    assert!(matches!(
        chosen.as_slice(),
        [CreationEvent::AbilityAdjustmentChosen { .. }]
    ));
    apply_creation_events(&mut state, &chosen);
    assert_eq!(state.draft.ability_adjustments[&option], vec![strength]);
    apply_creation_events(
        &mut state,
        &[CreationEvent::ConfiguredOptionRemoved {
            category,
            option: option.clone(),
        }],
    );
    assert!(!state.draft.ability_adjustments.contains_key(&option));
}
