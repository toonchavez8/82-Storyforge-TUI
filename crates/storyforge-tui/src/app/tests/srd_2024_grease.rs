//! Terminal cast and save/resume coverage for 2024 Grease.

use storyforge_core::{CombatAreaKind, CombatState, CombatTarget, ContentId, GameEvent};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, campaign_engine, load_campaign};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this integration test follows the terminal cast through save and resume"
)]
fn grease_applies_its_save_and_terrain_then_resumes() {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .as_ref()
        .expect("the Wizard campaign is loaded");
    let grease = ContentId::new("srd2024.spell.grease").expect("valid spell ID");
    let dexterity = ContentId::new("core.ability.dexterity").expect("valid ability ID");
    let prone = ContentId::new("srd2024.condition.prone").expect("valid condition ID");
    let mut state = app.engine.state().clone();
    let character = state.character.as_mut().expect("the Wizard is present");
    character.spellcasting.known_spells.push(grease.clone());
    character.spellcasting.prepared_spells.push(grease.clone());
    character.spellcasting.slots.insert(
        1,
        storyforge_core::CharacterResource {
            current: 1,
            maximum: 1,
        },
    );
    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice")
        .and_then(|choice| choice.combat.clone())
        .expect("the Wizard campaign defines a practice duel");
    setup.enemy_hp = 1_000;
    setup.enemy_attack_bonus = i8::MIN;
    setup.victory_target = None;
    setup
        .opponent
        .as_mut()
        .expect("the echo is modeled")
        .distance_feet = 5;
    setup
        .enemy_saving_throw_modifiers
        .insert(dexterity, i8::MIN);
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(1));
    app.engine = campaign_engine(state, campaign).expect("the duel engine initializes");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id == grease)
        .expect("Grease appears in the Wizard spellbook");
    assert_eq!(
        app.engine.player_spell_targets(&grease),
        Some(storyforge_core::SpellTargets::PointWithin { feet: 60 })
    );
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_area_center_feet_from_player, Some(5));
    app.update(UiAction::Confirm);
    assert!(
        !app.spellbook_casting(),
        "Grease should resolve: {:?}",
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
                        if resolution.spell == grease)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("casting Grease records its resolved spell event");
    assert!(matches!(
        cast.applications.as_slice(),
        [
            storyforge_core::SpellEffectApplication::Area { targets, .. },
            storyforge_core::SpellEffectApplication::CombatAreaCreated { area, .. }
        ] if targets.iter().any(|target| target.target == CombatTarget::Enemy
            && matches!(target.effects.as_slice(),
                [storyforge_core::SpellEffectApplication::SavingThrow {
                    success: false,
                    effects,
                    ..
                }] if matches!(effects.as_slice(),
                    [storyforge_core::SpellEffectApplication::ConditionsChanged {
                        condition,
                        current,
                        ..
                    }] if condition == &prone && current.iter().any(|active| {
                        active.target == CombatTarget::Enemy && active.condition == prone
                    }))))
            && area.kind == CombatAreaKind::DifficultTerrain
            && area.center_feet_from_player == 5
            && area.radius_feet == 5
            && area.rounds_remaining == 10
    ));
    assert!(
        app.engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.areas.len() == 1)
    );
    app.persist_save().expect("the Grease cast is saved");

    let save = std::fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the saved campaign can be read");
    let envelope = ron::from_str::<SaveEnvelope>(&save).expect("the save envelope is valid RON");
    assert!(envelope.payload.game.combat.as_ref().is_some_and(|combat| {
        combat.areas.iter().any(|area| {
            area.source_spell == grease && area.kind == CombatAreaKind::DifficultTerrain
        })
    }));

    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Grease cast and combat area resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.areas.iter().any(|area| {
                area.source_spell == grease
                    && area.kind == CombatAreaKind::DifficultTerrain
                    && area.rounds_remaining == 9
            })),
        "the saved practice duel should resume with Grease active"
    );
    assert!(resumed.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.magic_events.iter().any(|event| {
                matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == grease)
            })
    )));

    std::fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
