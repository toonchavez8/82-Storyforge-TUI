//! Terminal cast, repeated save, area, and resume coverage for Web.

use std::fs;

use storyforge_core::{
    CombatAreaKind, CombatState, CombatTarget, ContentId, GameEvent, SpellEffectApplication,
};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, campaign_engine, load_campaign};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this integration test follows Web through terminal casting and save/resume"
)]
fn web_restrains_the_target_and_resumes_its_area_and_repeat_save() {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .as_ref()
        .expect("the Wizard campaign is loaded");
    let web = ContentId::new("srd2024.spell.web").expect("valid spell ID");
    let restrained = ContentId::new("srd2024.condition.restrained").expect("valid condition ID");
    let dexterity = ContentId::new("core.ability.dexterity").expect("valid ability ID");
    let strength = ContentId::new("core.ability.strength").expect("valid ability ID");
    let mut state = app.engine.state().clone();
    let character = state.character.as_mut().expect("the Wizard is present");
    character.spellcasting.known_spells.push(web.clone());
    character.spellcasting.prepared_spells.push(web.clone());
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
        .expect("the Echo is modeled")
        .distance_feet = 30;
    setup
        .enemy_saving_throw_modifiers
        .insert(dexterity.clone(), i8::MIN);
    setup
        .enemy_ability_check_modifiers
        .insert(strength, i8::MIN);
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(1));
    app.engine = campaign_engine(state, campaign).expect("the duel engine initializes");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id == web)
        .expect("Web appears in the prepared spellbook");
    assert_eq!(
        app.engine.player_spell_targets(&web),
        Some(storyforge_core::SpellTargets::PointWithin { feet: 60 })
    );
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(2));
    app.update(UiAction::Confirm);
    assert!(!app.spellbook_casting(), "{:?}", app.creation_message);

    let cast = app
        .engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.magic_events.iter().any(|event| {
                    matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                        if resolution.spell == web)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the Web cast is recorded");
    assert!(matches!(
        cast.applications.as_slice(),
        [
            SpellEffectApplication::Area { targets, .. },
            SpellEffectApplication::CombatAreaCreated { area, .. }
        ] if targets.iter().any(|target| target.target == CombatTarget::Enemy
            && matches!(target.effects.as_slice(),
                [SpellEffectApplication::SavingThrow {
                    success: false,
                    effects,
                    ..
                }] if matches!(effects.as_slice(),
                    [SpellEffectApplication::ConditionsChanged {
                        condition,
                        current,
                        ..
                    }] if condition.as_str() == "srd2024.condition.restrained"
                        && current.iter().any(|active| {
                            active.target == CombatTarget::Enemy
                                && active.condition == *condition
                                && active.save_timing == storyforge_core::ConditionSaveTiming::StartOfTurn
                        }))))
            && area.kind == CombatAreaKind::DifficultTerrain
            && area.center_feet_from_player == 30
            && area.radius_feet == 10
            && area.rounds_remaining == 10
    ));

    let combat = app
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel continues");
    assert!(combat.conditions.iter().any(|active| {
        active.target == CombatTarget::Enemy
            && active.condition.as_str() == "srd2024.condition.restrained"
            && active
                .ends_on_save
                .as_ref()
                .is_some_and(|ability| ability == &dexterity)
    }));
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::CombatConditionSaveResolved {
            target: CombatTarget::Enemy,
            condition,
            timing: storyforge_core::ConditionSaveTiming::StartOfTurn,
            success: false,
            ..
        } if condition == &restrained
    )));
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::CombatConditionEscapeResolved {
            condition,
            success: false,
            check,
            dc,
        } if condition == &restrained && check.total < i16::from(*dc)
    )));
    assert!(combat.areas.iter().any(|area| {
        area.source_spell == web
            && area.kind == CombatAreaKind::DifficultTerrain
            && area.rounds_remaining == 9
    }));
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&2]
            .current,
        0
    );
    app.persist_save().expect("the Web cast is saved");

    let save = fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the save envelope can be read");
    let envelope = ron::from_str::<SaveEnvelope>(&save).expect("the save envelope is valid RON");
    assert!(envelope.payload.game.combat.as_ref().is_some_and(|combat| {
        combat
            .conditions
            .iter()
            .any(|active| active.condition == restrained && active.target == CombatTarget::Enemy)
            && combat.areas.iter().any(|area| area.source_spell == web)
    }));

    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Web cast and combat area resume");
    let resumed_combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel resumes");
    assert!(resumed_combat.conditions.iter().any(|active| {
        active.target == CombatTarget::Enemy
            && active.condition.as_str() == "srd2024.condition.restrained"
            && active.save_timing == storyforge_core::ConditionSaveTiming::StartOfTurn
    }));
    assert!(resumed_combat.areas.iter().any(|area| {
        area.source_spell == web
            && area.kind == CombatAreaKind::DifficultTerrain
            && area.rounds_remaining == 9
    }));
    assert!(resumed.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.magic_events.iter().any(|event| {
                matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == web)
            })
    )));

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
