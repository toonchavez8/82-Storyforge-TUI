//! Terminal targeting and save/resume coverage for upcast Longstrider.

use storyforge_core::{CombatState, CombatTarget, ContentId, GameEvent, MagicEvent};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::action::UiAction;

use super::super::{
    App, CampaignLaunchMode, Path, SAVE_SCHEMA_VERSION, SaveEnvelope, campaign_engine,
    load_campaign,
};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this integration test follows the terminal cast through persistence and resume"
)]
fn upcast_longstrider_selects_two_targets_and_resumes_from_schema_twelve() {
    assert_eq!(
        UiAction::from(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE)),
        UiAction::ToggleSpellTarget
    );
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut campaign = load_campaign(&pack).expect("the Wizard campaign loads");
    let save_dir = super::temporary_save_dir();
    campaign.root.clone_from(&save_dir);

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2024-wizard-level-three-spells.ron");
    let old_save = std::fs::read_to_string(fixture).expect("the Wizard spell fixture exists");
    assert_eq!(old_save.matches("srd2024.spell.fireball").count(), 4);
    let prepared_save = old_save.replace("srd2024.spell.fireball", "srd2024.spell.longstrider");
    std::fs::write(save_dir.join(".storyforge-save.ron"), prepared_save)
        .expect("the fixture save is written to a temporary campaign root");

    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the fixture character migrates into the current ruleset");
    let campaign = app.campaign.as_ref().expect("the campaign remains loaded");
    let mut state = app.engine.state().clone();
    let setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice")
        .and_then(|choice| choice.combat.clone())
        .expect("the Wizard campaign defines a practice duel");
    let mut setup = setup;
    setup
        .opponent
        .as_mut()
        .expect("the echo is modeled")
        .distance_feet = 5;
    state.combat = Some(CombatState::from_setup(setup));
    app.engine = campaign_engine(state, campaign).expect("the duel engine initializes");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id.as_str() == "srd2024.spell.longstrider")
        .expect("the fixture prepares Longstrider");
    app.update(UiAction::CastSpell);
    app.update(UiAction::MoveRight);
    assert_eq!(app.spellbook_cast_slot, Some(2));
    app.update(UiAction::CycleSelectionMode);
    assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
    app.update(UiAction::ToggleSpellTarget);
    assert_eq!(
        app.spellbook_selected_cast_targets(),
        [CombatTarget::Enemy, CombatTarget::Player]
    );
    app.update(UiAction::Confirm);

    let longstrider = ContentId::new("srd2024.spell.longstrider").expect("valid spell ID");
    let cast = app
        .engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(
                        event,
                        MagicEvent::SpellCastResolved { resolution }
                            if resolution.spell == longstrider
                    )
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("one targeted Longstrider event is recorded");
    assert_eq!(cast.target, CombatTarget::Enemy);
    assert_eq!(cast.additional_targets, [CombatTarget::Player]);
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard character remains present")
            .spellcasting
            .slots[&2]
            .current,
        2,
        "one second-level slot is spent for both targets"
    );
    assert!(app.engine.state().combat.as_ref().is_some_and(|combat| {
        [CombatTarget::Enemy, CombatTarget::Player]
            .into_iter()
            .all(|target| {
                combat.conditions.iter().any(|condition| {
                    condition.target == target
                        && condition.condition.as_str() == "srd2024.condition.longstrider"
                })
            })
    }));
    app.persist_save().expect("the multi-target cast is saved");

    let save = std::fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the saved campaign can be read");
    let envelope = ron::from_str::<SaveEnvelope>(&save).expect("the save envelope is valid RON");
    assert_eq!(envelope.schema_version, SAVE_SCHEMA_VERSION);
    let saved_cast = envelope
        .payload
        .game
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(
                        event,
                        MagicEvent::SpellCastResolved { resolution }
                            if resolution.spell == longstrider
                    )
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the multi-target cast is in the save");
    assert_eq!(saved_cast.additional_targets, [CombatTarget::Player]);

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root = save_dir.clone();
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the targeted spell and schema-12 save resume");
    let resumed_cast = resumed
        .engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(
                        event,
                        MagicEvent::SpellCastResolved { resolution }
                            if resolution.spell == longstrider
                    )
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the resumed event log retains the multi-target cast");
    assert_eq!(resumed_cast.additional_targets, [CombatTarget::Player]);
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                [CombatTarget::Enemy, CombatTarget::Player]
                    .into_iter()
                    .all(|target| {
                        combat.conditions.iter().any(|condition| {
                            condition.target == target
                                && condition.condition.as_str() == "srd2024.condition.longstrider"
                        })
                    })
            })
    );

    std::fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
