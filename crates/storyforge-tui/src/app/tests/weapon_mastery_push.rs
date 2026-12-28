//! Save and resume coverage for the 2024 Push mastery.

use std::{fs, path::Path};

use storyforge_core::{CombatAction, GameCommand, GameEvent};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
fn saved_push_duel_keeps_the_forced_distance_after_resume() {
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
            "selections: { \"srd2024.category.weapon-mastery\": [\"srd2024.option.mastery-greatclub\"] },",
        )
        .replace(
            "Skill: [",
            "Weapon: [\"srd2024.proficiency.simple\"], Skill: [",
        )
        .replace(
            "unique_items: {},",
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2024.item.greatclub\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 2,")
        .replace("weapon: None,", "weapon: Some((1)),")
        .replace("distance_feet: 30,", "distance_feet: 5,")
        .replace("enemy_ac: 11,", "enemy_ac: 5,")
        .replace("enemy_speed_feet: 30,", "enemy_speed_feet: 0,");
    fs::write(campaign.root.join(".storyforge-save.ron"), selected_fixture)
        .expect("the prepared Push save should be written");
    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared duel should resume");

    assert!(app.engine.duel_weapon_strike_available());
    assert!(app.combat_actions().contains(&CombatAction::WeaponStrike));
    let events = app.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let push = events
        .iter()
        .find(|event| matches!(event, GameEvent::CombatWeaponMasteryPushApplied { .. }))
        .expect("the selected Greatclub hit should record Push movement");
    assert!(matches!(
        push,
        GameEvent::CombatWeaponMasteryPushApplied {
            previous_distance_feet: 5,
            pushed_feet: 10,
            current_distance_feet: 15,
            ..
        }
    ));
    assert_eq!(
        crate::ui::game_event_line(push, &[]),
        "Push moved the opponent 10 feet away."
    );
    assert_eq!(
        app.engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .setup
            .opponent
            .unwrap()
            .distance_feet,
        15
    );

    app.persist_save().expect("the Push duel should save");
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Push duel should resume");
    assert_eq!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .setup
            .opponent
            .unwrap()
            .distance_feet,
        15
    );
}
