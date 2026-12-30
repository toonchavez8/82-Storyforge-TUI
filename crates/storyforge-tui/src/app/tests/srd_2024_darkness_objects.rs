//! Object-centered Darkness target selection and save/resume coverage.

use std::fs;

use storyforge_core::{CombatState, ContentId, GameEvent};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, campaign_engine, load_campaign};

/// Keep cast, serialized save, and resume assertions together for one fixture.
#[test]
#[allow(clippy::too_many_lines)]
fn spellbook_targets_unattended_objects_and_resumes_the_centered_area() {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .as_mut()
        .expect("the Wizard campaign is loaded");
    let darkness = ContentId::new("srd2024.spell.darkness").expect("valid spell ID");
    let mut state = app.engine.state().clone();
    let character = state.character.as_mut().expect("the Wizard is present");
    character.spellcasting.known_spells.push(darkness.clone());
    character
        .spellcasting
        .prepared_spells
        .push(darkness.clone());
    character.spellcasting.slots.insert(
        2,
        storyforge_core::CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice")
        .and_then(|choice| choice.combat.clone())
        .expect("the Wizard campaign defines a practice duel");
    assert_eq!(setup.initial_dropped_objects.len(), 1);
    let mut combat = CombatState::from_setup(setup);
    combat.enemy_hp = 1_000;
    combat.setup.enemy_attack_bonus = i8::MIN;
    state.combat = Some(combat);
    state.player_character = Some(crate::headless_character(1));
    app.engine = campaign_engine(state, campaign).expect("the duel engine initializes");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id == darkness)
        .expect("Darkness appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert!(
        app.spellbook_condition_cure_summary()
            .is_some_and(|summary| summary.contains("uncovered unattended object"))
    );
    app.update(UiAction::CycleConditionCureNext);
    assert_eq!(
        app.spellbook_cast_held_object
            .as_ref()
            .map(ContentId::as_str),
        Some("glass.object.practice-lantern")
    );
    assert_eq!(app.spellbook_cast_area_center_feet_from_player, Some(30));
    assert!(
        app.spellbook_condition_cure_summary()
            .is_some_and(|summary| summary.contains("Practice Lantern at 30 feet"))
    );
    app.update(UiAction::Confirm);
    assert!(
        !app.spellbook_casting(),
        "object-centered Darkness should resolve: {:?}",
        app.creation_message
    );

    let cast = app
        .engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                        if resolution.spell == darkness)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("object-centered Darkness records the resolved spell event");
    assert_eq!(
        cast.held_object_target.as_ref().map(ContentId::as_str),
        Some("glass.object.practice-lantern")
    );
    assert!(matches!(
        cast.applications.as_slice(),
        [storyforge_core::SpellEffectApplication::CombatAreaCreated { area, .. }]
            if area.center_feet_from_player == 30
    ));
    app.persist_save().expect("the Darkness cast is saved");

    let save = fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the saved campaign can be read");
    let envelope = ron::from_str::<SaveEnvelope>(&save).expect("the save envelope is valid RON");
    assert!(envelope.payload.game.combat.as_ref().is_some_and(|combat| {
        combat
            .areas
            .iter()
            .any(|area| area.source_spell == darkness && area.center_feet_from_player == 30)
    }));

    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the object-centered Darkness cast and area resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.areas.iter().any(|area| {
                    area.source_spell == darkness
                        && area.center_feet_from_player == 30
                        && area.rounds_remaining == 99
                })
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
