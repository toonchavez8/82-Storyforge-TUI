//! Terminal action and save-resume coverage for the 2024 Nick mastery.

use std::{fs, path::Path};

use storyforge_core::{CombatAction, CombatActor, GameCommand, GameEvent};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
fn selected_nick_uses_two_light_weapons_and_resumes_from_the_terminal_save() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut campaign = App::load_new_pack(&pack)
        .expect("the 2024 Wizard campaign should load")
        .campaign
        .expect("the loaded app should keep its campaign");
    campaign.root = temporary_save_dir();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the 2024 Wizard campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root = campaign.root.clone();

    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2024-wizard-chain-lightning.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the combat fixture should be readable");
    let selected_fixture = fixture
        .replace(
            "selections: {},",
            "selections: { \"srd2024.category.weapon-mastery\": [\"srd2024.option.mastery-sickle\"] },",
        )
        .replace(
            "Skill: [",
            "Weapon: [\"srd2024.proficiency.simple\"], Skill: [",
        )
        .replace(
            "unique_items: {},",
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2024.item.sickle\", charges: None, quality: Standard, custom_name: None), (2): (instance_id: (2), definition_id: \"srd2024.item.sickle\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 3,")
        .replace(
            "weapon: None,",
            "weapon: Some((1)), offhand_weapon: Some((2)),",
        )
        .replace("distance_feet: 30,", "distance_feet: 5,")
        .replace("enemy_ac: 11,", "enemy_ac: 5,")
        .replace("enemy_speed_feet: 30,", "enemy_speed_feet: 0,")
        .replace("bonus_action_used: false,", "bonus_action_used: true,");
    fs::write(campaign.root.join(".storyforge-save.ron"), selected_fixture)
        .expect("the prepared Nick save should be written");

    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared two-weapon duel should resume");
    assert!(app.engine.duel_nick_offhand_attack_available());
    assert!(
        app.combat_actions()
            .contains(&CombatAction::WeaponStrikeWithOffhand),
        "selected Nick should remain available after the Bonus Action was spent"
    );

    let events = app.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrikeWithOffhand,
    });
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    assert!(events.contains(&GameEvent::CombatOffhandAttackStarted));
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                GameEvent::CombatAttackResolved {
                    attacker: CombatActor::Player,
                    ..
                }
            ))
            .count(),
        2,
        "the Attack action should resolve its main and Nick attacks"
    );

    app.persist_save().expect("the Nick duel should save");
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Nick duel should resume");
    assert!(
        resumed
            .engine
            .state()
            .event_log
            .contains(&GameEvent::CombatOffhandAttackStarted),
        "resume should preserve the serialized Nick attack marker"
    );
}
