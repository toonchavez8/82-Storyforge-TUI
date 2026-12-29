//! Level-six Wizard cast and save-resume coverage for Freezing Sphere.

use std::{fs, path::Path};

use storyforge_core::{CombatTarget, ContentId, DiceGroup, GameEvent, SpellEffectApplication};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, SaveEnvelope, Screen, campaign_engine, load_campaign};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the integration test follows a real level-eleven Wizard through cast and resume"
)]
fn level_eleven_wizard_casts_freezing_sphere_and_resumes_the_resolved_save() {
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
    let chain_lightning = "srd2024.spell.chain-lightning";
    let freezing_sphere = "srd2024.spell.freezing-sphere";
    assert_eq!(fixture.matches(chain_lightning).count(), 4);
    let fixture = fixture.replace(chain_lightning, freezing_sphere);
    let envelope: SaveEnvelope = ron::from_str(&fixture).expect("the level-eleven fixture parses");
    let state = envelope.payload.game;
    let spell = ContentId::new(freezing_sphere).expect("valid Freezing Sphere ID");
    let cold = ContentId::new("srd2024.damage.cold").expect("valid cold damage ID");
    let wizard = state.character.as_ref().expect("the fixture has a Wizard");
    assert_eq!(wizard.classes[0].level, 11);
    assert!(wizard.spellcasting.known_spells.contains(&spell));
    assert!(wizard.spellcasting.prepared_spells.contains(&spell));
    assert_eq!(
        wizard
            .spellcasting
            .slots
            .get(&6)
            .expect("the level-eleven Wizard has a sixth-level slot")
            .current,
        1
    );

    app.engine = campaign_engine(state, &campaign).expect("the fixture duel initializes");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;
    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Freezing Sphere appears in the prepared spellbook");
    assert_eq!(
        app.engine.player_spell_targets(&spell),
        Some(storyforge_core::SpellTargets::PointWithin { feet: 300 })
    );

    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(6));
    assert_eq!(app.spellbook_cast_area_center_feet_from_player, Some(30));
    app.update(UiAction::Confirm);
    assert!(
        !app.spellbook_casting(),
        "Freezing Sphere should resolve: {:?}",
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
        .expect("the resolved spell event is saved");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::Area {
            center_feet_from_player: Some(30),
            radius_feet: 60,
            targets,
            ..
        }] if targets.iter().any(|target| target.target == CombatTarget::Enemy
            && matches!(target.effects.as_slice(),
                [SpellEffectApplication::SavingThrow { effects, .. }]
                if matches!(effects.as_slice(), [SpellEffectApplication::Damage {
                    damage_type,
                    roll,
                    ..
                }] if damage_type == &cold
                    && roll.request.dice == [DiceGroup { count: 10, sides: 6 }]
                    && roll.request.modifier == 0)))
    ));
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&6]
            .current,
        0
    );
    app.persist_save().expect("the resolved cast is saved");

    let resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    let mut resume_campaign = resume_campaign;
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the resolved Freezing Sphere cast resumes");
    assert!(resumed.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.magic_events.iter().any(|event| {
                matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == spell)
            })
    )));
    assert_eq!(
        resumed
            .engine
            .state()
            .character
            .as_ref()
            .expect("the resumed Wizard remains active")
            .spellcasting
            .slots[&6]
            .current,
        0
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
