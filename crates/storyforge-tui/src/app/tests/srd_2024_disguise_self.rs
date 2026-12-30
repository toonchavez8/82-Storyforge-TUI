//! Terminal casting and save/resume coverage for Disguise Self.

use std::{fs, path::Path};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use storyforge_core::{CombatTarget, ContentId};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, Screen, campaign_engine, load_campaign};

#[test]
fn disguise_self_casts_edits_appearance_and_resumes() {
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
    let spell_id = "srd2024.spell.disguise-self";
    assert_eq!(fixture.matches(source_spell).count(), 4);
    let fixture = fixture.replace(source_spell, spell_id);
    let envelope: SaveEnvelope = ron::from_str(&fixture).expect("the fixture parses");
    let mut state = envelope.payload.game;
    state
        .combat
        .as_mut()
        .expect("the fixture has a practice duel")
        .setup
        .enemy_attack_bonus = i8::MIN;
    app.engine = campaign_engine(state, &campaign).expect("the fixture duel initializes");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;

    let spell = ContentId::new(spell_id).expect("valid spell ID");
    let condition = ContentId::new("srd2024.condition.disguise-self").expect("valid condition ID");
    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Disguise Self appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(1));
    assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
    app.update(UiAction::Confirm);
    assert!(!app.spellbook_casting(), "{:?}", app.creation_message);
    assert!(
        app.engine
            .appearance_conditions()
            .iter()
            .any(|(active, _)| { active == &condition })
    );

    app.update(UiAction::Back);
    assert_eq!(app.screen, Screen::Story, "{:?}", app.creation_message);
    app.update(UiAction::OpenConditionAppearance);
    assert_eq!(app.screen, Screen::ConditionAppearance);
    app.update(UiAction::Confirm);
    for character in "A silver-haired academy archivist".chars() {
        app.handle_event(&Event::Key(KeyEvent::new(
            KeyCode::Char(character),
            KeyModifiers::NONE,
        )));
    }
    app.handle_event(&Event::Key(KeyEvent::new(
        KeyCode::Enter,
        KeyModifiers::NONE,
    )));
    assert_eq!(app.screen, Screen::Story, "{:?}", app.creation_message);
    assert!(
        app.engine
            .appearance_conditions()
            .iter()
            .any(|(active, description)| {
                active == &condition
                    && description.as_deref() == Some("A silver-haired academy archivist")
            })
    );

    let save = fs::read_to_string(save_dir.join(".storyforge-save.ron"))
        .expect("the appearance edit is saved");
    let saved: SaveEnvelope = ron::from_str(&save).expect("the save envelope is valid RON");
    assert!(saved.payload.game.combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|active| {
            active.target == CombatTarget::Player
                && active.condition == condition
                && active.appearance_description.as_deref()
                    == Some("A silver-haired academy archivist")
        })
    }));

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Disguise Self description resumes");
    assert!(
        resumed
            .engine
            .appearance_conditions()
            .iter()
            .any(|(active, description)| {
                active == &condition
                    && description.as_deref() == Some("A silver-haired academy archivist")
            })
    );
    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
