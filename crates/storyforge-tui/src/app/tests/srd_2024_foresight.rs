//! Terminal casting and save/resume coverage for the modeled Foresight effect.

use std::fs;

use storyforge_core::{CharacterResource, CombatState, CombatTarget, ContentId};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, campaign_engine, load_campaign};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the regression follows a level-seventeen cast through save and resume"
)]
fn foresight_casts_on_self_and_resumes_its_eight_hour_condition() {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .as_ref()
        .expect("the Wizard campaign is loaded");
    let foresight = ContentId::new("srd2024.spell.foresight").expect("valid spell ID");
    let condition = ContentId::new("srd2024.condition.foresight").expect("valid condition ID");
    let wizard = campaign
        .ruleset
        .catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
        .expect("the Wizard progression exists");
    let level_seventeen = wizard
        .progression_at(17)
        .expect("level seventeen spell slots exist");

    let mut state = app.engine.state().clone();
    let character = state.character.as_mut().expect("the Wizard is present");
    character.classes[0].level = 17;
    character.spellcasting.known_spells = wizard
        .spell_grants
        .iter()
        .find(|grant| grant.source == wizard.class_id)
        .expect("the Wizard spell grant exists")
        .spells
        .iter()
        .filter(|id| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .any(|spell| &spell.id == *id && spell.level > 0)
        })
        .cloned()
        .collect();
    character.spellcasting.prepared_spells = vec![foresight.clone()];
    character.spellcasting.slots = level_seventeen
        .slot_maxima
        .iter()
        .enumerate()
        .filter(|(_, maximum)| **maximum > 0)
        .map(|(index, maximum)| {
            (
                u8::try_from(index + 1).expect("spell slot level fits"),
                CharacterResource {
                    current: i32::from(*maximum),
                    maximum: i32::from(*maximum),
                },
            )
        })
        .collect();
    assert_eq!(character.spellcasting.known_spells.len(), 40);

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
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(17));
    app.engine = campaign_engine(state, campaign).expect("the level-seventeen duel initializes");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id == foresight)
        .expect("Foresight appears in the prepared spellbook");
    assert_eq!(
        app.engine.player_spell_targets(&foresight),
        Some(storyforge_core::SpellTargets::SelfOnly)
    );
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(9));
    assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
    app.update(UiAction::Confirm);
    assert!(!app.spellbook_casting(), "{:?}", app.creation_message);

    let active = app
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel continues")
        .conditions
        .iter()
        .find(|active| active.target == CombatTarget::Player && active.condition == condition)
        .expect("Foresight remains active on the caster");
    assert!(active.rounds_remaining > 0 && active.rounds_remaining <= 4800);
    app.persist_save().expect("the Foresight cast is saved");

    let save = fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the saved envelope can be read");
    let envelope = ron::from_str::<SaveEnvelope>(&save).expect("the save envelope is valid RON");
    assert!(envelope.payload.game.combat.as_ref().is_some_and(|combat| {
        combat
            .conditions
            .iter()
            .any(|active| active.target == CombatTarget::Player && active.condition == condition)
    }));

    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("Foresight and its duration resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .expect("the duel resumes")
            .conditions
            .iter()
            .any(|active| {
                active.target == CombatTarget::Player
                    && active.condition == condition
                    && active.rounds_remaining > 0
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
