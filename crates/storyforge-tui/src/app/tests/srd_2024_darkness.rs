//! Terminal casting and save/resume coverage for 2024 Darkness.

use std::fs;

use storyforge_core::{CombatAreaKind, CombatState, ContentId, GameEvent};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, campaign_engine, load_campaign};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this integration test follows Darkness through terminal casting and save/resume"
)]
fn darkness_casts_from_the_spellbook_and_resumes_its_area() {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .as_mut()
        .expect("the Wizard campaign is loaded");
    let light_condition =
        ContentId::new("test.condition.outside-lumos").expect("valid light condition ID");
    campaign
        .ruleset
        .catalog
        .conditions
        .push(ron::from_str::<storyforge_core::ConditionDefinition>(
            r#"(id: "test.condition.outside-lumos", title: "Lumos", description: "A focused cone of light.", tags: [emits_light(bright_cone_feet: 15, dim_extension_feet: 15)])"#,
        )
        .expect("the light fixture condition is valid"));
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
        .expect("the Practice Echo is modeled")
        .distance_feet = 40;
    let mut combat = CombatState::from_setup(setup);
    combat.conditions.push(storyforge_core::CombatCondition {
        appearance_description: None,
        target: storyforge_core::CombatTarget::Enemy,
        condition: light_condition.clone(),
        source_spell: Some(ContentId::new("test.spell.lumos").expect("valid source spell ID")),
        source_spell_level: Some(0),
        concentration_slot_level: None,
        rounds_remaining: 40,
        ends_on_save: None,
        save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    state.combat = Some(combat);
    state.player_character = Some(crate::headless_character(1));
    app.engine = campaign_engine(state, campaign).expect("the duel engine initializes");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id == darkness)
        .expect("Darkness appears in the prepared spellbook");
    assert_eq!(
        app.engine.player_spell_targets(&darkness),
        Some(storyforge_core::SpellTargets::PointWithin { feet: 60 })
    );
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    app.spellbook_cast_area_center_feet_from_player = Some(0);
    assert_eq!(app.spellbook_cast_area_center_feet_from_player, Some(0));
    app.update(UiAction::Confirm);
    assert!(
        !app.spellbook_casting(),
        "Darkness should resolve: {:?}",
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
        .expect("casting Darkness records the resolved spell event");
    assert!(matches!(
        cast.applications.as_slice(),
        [storyforge_core::SpellEffectApplication::CombatAreaCreated {
            area,
            dispelled_conditions,
        }] if area.kind == CombatAreaKind::HeavyObscurement
            && area.center_feet_from_player == 0
            && area.radius_feet == 15
            && area.rounds_remaining == 100
            && area.requires_concentration
            && dispelled_conditions.len() == 1
            && dispelled_conditions[0].target == storyforge_core::CombatTarget::Enemy
            && dispelled_conditions[0].condition == light_condition
    ));
    app.persist_save().expect("the Darkness cast is saved");

    let save = fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the saved campaign can be read");
    let envelope = ron::from_str::<SaveEnvelope>(&save).expect("the save envelope is valid RON");
    assert!(envelope.payload.game.combat.as_ref().is_some_and(|combat| {
        combat.areas.iter().any(|area| {
            area.source_spell == darkness
                && area.kind == CombatAreaKind::HeavyObscurement
                && area.center_feet_from_player == 0
        })
    }));
    assert!(envelope.payload.game.combat.as_ref().is_some_and(|combat| {
        combat
            .conditions
            .iter()
            .all(|condition| condition.condition != light_condition)
    }));

    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign
        .ruleset
        .catalog
        .conditions
        .push(ron::from_str::<storyforge_core::ConditionDefinition>(
            r#"(id: "test.condition.outside-lumos", title: "Lumos", description: "A focused cone of light.", tags: [emits_light(bright_cone_feet: 15, dim_extension_feet: 15)])"#,
        )
        .expect("the light fixture condition is valid"));
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Darkness cast and area resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.areas.iter().any(|area| {
                area.source_spell == darkness
                    && area.kind == CombatAreaKind::HeavyObscurement
                    && area.center_feet_from_player == 0
                    && area.rounds_remaining == 99
            })),
        "the saved practice duel should resume with Darkness active"
    );
    assert!(resumed.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.magic_events.iter().any(|event| {
                matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == darkness)
            })
    )));
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .conditions
                    .iter()
                    .all(|condition| condition.condition != light_condition)
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
