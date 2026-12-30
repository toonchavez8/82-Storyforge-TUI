//! Power Word Kill's HP branches through the terminal spellbook and save replay.

use std::path::Path;

use storyforge_core::{
    CharacterResource, CombatState, CombatTarget, ContentId, GameEvent, SpellEffectApplication,
};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, campaign_engine, load_campaign};

const SPELL_ID: &str = "srd2024.spell.power-word-kill";

#[test]
fn current_2024_wizard_release_registers_exact_predecessors() {
    let standalone_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
    let standalone =
        storyforge_content::load_ruleset(&standalone_path).expect("the standalone 2024 SRD loads");
    assert_eq!(standalone.manifest.version, "0.1.68");
    assert_eq!(
        standalone.fingerprint,
        "968c7734438442c61bac3cd1ec2367ea445d1ced9eb0b7837492b80e23f97147"
    );
    let standalone_predecessor =
        super::super::previous_srd_fingerprints(standalone.manifest.id.as_str(), &standalone)
            .expect("standalone migration history is registered")
            .last()
            .copied()
            .expect("the latest standalone predecessor is recorded");
    assert_eq!(
        standalone_predecessor,
        (
            "0.1.67",
            "f161e7208b851a749ed25189403b0253fa24a79014ce93d196f097c9b03e206d"
        )
    );

    let campaign_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let campaign = load_campaign(&campaign_path).expect("the Wizard campaign loads");
    assert_eq!(campaign.manifest.version, "0.1.34");
    assert_eq!(
        campaign.fingerprint,
        "990ffece0a1c296343caecbe59354020288dbf70de0afd57a390db76724bbd46"
    );
    assert_eq!(campaign.ruleset.manifest.version, "0.1.64");
    assert_eq!(
        campaign.ruleset.fingerprint,
        "b2a231a9c89c5e724840f80c1f47836c337c6c2b9b553e124638fca9b9f58af7"
    );
    let embedded_predecessor = super::super::previous_srd_fingerprints(
        campaign.ruleset.manifest.id.as_str(),
        &campaign.ruleset,
    )
    .expect("embedded ruleset migration history is registered")
    .last()
    .copied()
    .expect("the latest embedded predecessor is recorded");
    assert_eq!(
        embedded_predecessor,
        (
            "0.1.63",
            "0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb"
        )
    );
    assert_eq!(
        super::super::previous_srd_campaign_fingerprint(&campaign, embedded_predecessor.1,),
        "672cc3a966128b8cfe1485768749f718228c8e968f2a8f0eaaff7bf8059795b7"
    );
}

fn level_seventeen_fixture(target_hit_points: i32) -> (App, std::path::PathBuf) {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .as_ref()
        .expect("the Wizard campaign is loaded");
    let spell = ContentId::new(SPELL_ID).expect("Power Word Kill ID is valid");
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
                .any(|definition| &definition.id == *id && definition.level > 0)
        })
        .cloned()
        .collect();
    character.spellcasting.prepared_spells = vec![spell];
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

    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice")
        .and_then(|choice| choice.combat.clone())
        .expect("the Wizard campaign defines a practice duel");
    setup.enemy_hp = target_hit_points;
    setup.enemy_attack_bonus = i8::MIN;
    setup.victory_target = None;
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(17));
    app.engine = campaign_engine(state, campaign).expect("the level-seventeen duel initializes");
    (app, save_dir)
}

#[expect(
    clippy::too_many_lines,
    reason = "one end-to-end fixture verifies both the cast snapshot and save resume"
)]
fn cast_and_resume(target_hit_points: i32, expected_kill: bool) {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let (mut app, save_dir) = level_seventeen_fixture(target_hit_points);
    let spell = ContentId::new(SPELL_ID).expect("Power Word Kill ID is valid");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Power Word Kill appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(9));
    assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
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
                        if resolution.spell == spell)
                }) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the Power Word Kill cast is recorded");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::ConditionalByTargetHitPoints {
            target_hit_points: recorded_hit_points,
            threshold: 100,
            at_or_below,
            application,
            ..
        }] if *recorded_hit_points == target_hit_points
            && *at_or_below == expected_kill
            && if expected_kill {
                matches!(application.as_ref(), SpellEffectApplication::TargetKilled {
                    target: CombatTarget::Enemy,
                    previous_hit_points,
                } if *previous_hit_points == target_hit_points)
            } else {
                matches!(application.as_ref(), SpellEffectApplication::Damage {
                    target: CombatTarget::Enemy,
                    damage_type,
                    previous_hit_points,
                    ..
                } if damage_type.as_str() == "srd2024.damage.psychic"
                    && *previous_hit_points == target_hit_points)
            }
    ));
    let combat = app
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel remains saved");
    if expected_kill {
        assert_eq!(combat.enemy_hp, 0);
    } else {
        assert!(combat.enemy_hp < target_hit_points);
    }
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&9]
            .current,
        0
    );
    app.persist_save()
        .expect("the Power Word Kill cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the saved Power Word Kill cast resumes");
    let combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel resumes");
    assert_eq!(
        combat.enemy_hp,
        app.engine.state().combat.as_ref().unwrap().enemy_hp
    );
    assert_eq!(
        resumed
            .engine
            .state()
            .character
            .as_ref()
            .expect("the resumed Wizard remains active")
            .spellcasting
            .slots[&9]
            .current,
        0
    );
    std::fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}

#[test]
fn power_word_kill_defeats_a_target_at_100_hp_and_resumes() {
    cast_and_resume(100, true);
}

#[test]
fn power_word_kill_deals_psychic_damage_above_100_hp_and_resumes() {
    cast_and_resume(101, false);
}
