//! Greater Invisibility cast and save-resume coverage for the 2024 Wizard.

use std::{fs, path::Path};

use storyforge_core::{CombatTarget, ContentId, GameEvent, SpellEffectApplication};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, Screen, campaign_engine, load_campaign};

#[test]
fn level_eleven_wizard_casts_greater_invisibility_and_resumes_its_condition() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut app = App::load_new_pack(&pack).expect("the Wizard campaign loads");
    let save_dir = super::temporary_save_dir();
    let mut campaign = app
        .campaign
        .take()
        .expect("the Wizard campaign remains loaded");
    campaign.root.clone_from(&save_dir);

    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2024-wizard-chain-lightning.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the level-eleven fixture is readable");
    let source_spell = "srd2024.spell.chain-lightning";
    let spell_id = "srd2024.spell.greater-invisibility";
    assert_eq!(fixture.matches(source_spell).count(), 4);
    let fixture = fixture.replace(source_spell, spell_id);
    let envelope: SaveEnvelope = ron::from_str(&fixture).expect("the level-eleven fixture parses");
    let state = envelope.payload.game;
    let spell = ContentId::new(spell_id).expect("valid spell ID");

    app.engine = campaign_engine(state, &campaign).expect("the fixture duel initializes");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;
    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Greater Invisibility appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert_eq!(app.spellbook_cast_slot, Some(4));
    assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
    app.update(UiAction::Confirm);
    assert!(
        !app.spellbook_casting(),
        "Greater Invisibility should resolve: {:?}",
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
                        if resolution.spell == spell)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the resolved cast event is saved");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::ConditionsChanged {
            target: CombatTarget::Player,
            condition,
            current,
            ..
        }] if condition.as_str() == "srd2024.condition.greater-invisibility"
            && current.iter().any(|active| {
                active.rounds_remaining > 0 && active.rounds_remaining <= 10
            })
    ));
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&4]
            .current,
        2
    );
    app.persist_save().expect("the resolved cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the resolved Greater Invisibility cast resumes");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.conditions.iter().any(|active| {
                    active.target == CombatTarget::Player
                        && active.condition.as_str() == "srd2024.condition.greater-invisibility"
                        && active.rounds_remaining > 0
                })
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
