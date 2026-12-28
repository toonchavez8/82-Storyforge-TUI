//! Terminal action and save/resume coverage for 2014 thrown weapons.

use std::{fs, path::Path};

use storyforge_core::{CombatAction, EquipmentSlot, GameEvent};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this regression covers throw, recovery, and both save/resume boundaries"
)]
fn javelin_throw_and_pickup_are_offered_across_save_resume() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard");
    let mut campaign = App::load_new_pack(&pack)
        .expect("the 2014 Wizard campaign should load")
        .campaign
        .expect("the loaded app should keep its campaign");
    campaign.root = temporary_save_dir();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the 2014 Wizard campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root = campaign.root.clone();
    let mut final_campaign = App::load_new_pack(&pack)
        .expect("the 2014 Wizard campaign should reload for the final resume")
        .campaign
        .expect("the loaded app should keep its campaign");
    final_campaign.root = campaign.root.clone();

    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2014-wizard-ice-storm.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the combat fixture should be readable");
    let selected_fixture = fixture
        .replace(
            "unique_items: {},",
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2014.item.javelin\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 2,")
        .replace("weapon: None,", "weapon: Some((1)),")
        .replace("enemy_hp: 100,", "enemy_hp: 200,")
        .replace("enemy_ac: 11,", "enemy_ac: 5,")
        .replace("distance_feet: 30,", "distance_feet: 5,");
    fs::write(campaign.root.join(".storyforge-save.ron"), selected_fixture)
        .expect("the prepared duel should be written");

    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared javelin duel should resume");
    assert!(app.engine.duel_weapon_throw_available());
    let throw_index = app
        .combat_actions()
        .iter()
        .position(|action| *action == CombatAction::WeaponThrow)
        .expect("Throw equipped weapon should be offered");
    let event_start = app.engine.state().event_log.len();
    assert!(app.transcript_select(throw_index));
    assert!(
        app.engine.state().event_log[event_start..]
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponThrown { .. }))
    );
    let instance_id = app.engine.state().combat.as_ref().unwrap().dropped_objects[0]
        .player_item
        .as_ref()
        .unwrap()
        .instance_id;
    app.persist_save()
        .expect("the dropped javelin should be saved");

    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the dropped javelin should resume");
    if resumed
        .engine
        .state()
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_enemy_attack.is_some())
    {
        resumed.update(crate::action::UiAction::Back);
    }
    let recover_index = resumed
        .combat_actions()
        .iter()
        .position(|action| *action == CombatAction::RecoverThrownWeapon { object_index: 0 })
        .expect("the in-range dropped javelin should be offered for pickup");
    let event_start = resumed.engine.state().event_log.len();
    assert!(resumed.transcript_select(recover_index));
    assert!(
        resumed.engine.state().event_log[event_start..]
            .iter()
            .any(|event| matches!(event, GameEvent::CombatThrownWeaponRecovered { .. })),
        "recovery events: {:?}",
        &resumed.engine.state().event_log[event_start..]
    );
    assert!(
        resumed
            .engine
            .state()
            .inventory
            .unique_items()
            .contains_key(&instance_id)
    );
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .dropped_objects
            .is_empty()
    );
    assert!(
        resumed
            .engine
            .state()
            .equipment
            .equipped_in(EquipmentSlot::Weapon)
            .is_none()
    );

    resumed
        .persist_save()
        .expect("the recovered javelin should be saved");
    let final_resume = App::load_campaign_mode(final_campaign, CampaignLaunchMode::Load)
        .expect("the recovered javelin should resume");
    assert!(
        final_resume
            .engine
            .state()
            .inventory
            .unique_items()
            .contains_key(&instance_id)
    );
}
