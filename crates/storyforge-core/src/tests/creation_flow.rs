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
