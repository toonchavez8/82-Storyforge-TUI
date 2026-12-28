//! Terminal save/resume coverage for the optional 2014 offhand prompt.

use std::{fs, path::Path};

use storyforge_core::{CombatAction, GameEvent};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
fn offhand_bonus_attack_is_offered_after_the_main_attack_and_survives_resume() {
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
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2014.item.shortsword\", charges: None, quality: Standard, custom_name: None), (2): (instance_id: (2), definition_id: \"srd2014.item.shortsword\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 3,")
        .replace("weapon: None,", "weapon: Some((1)), offhand_weapon: Some((2)),")
        .replace("enemy_hp: 100,", "enemy_hp: 200,")
        .replace("enemy_ac: 11,", "enemy_ac: 5,")
        .replace("distance_feet: 30,", "distance_feet: 5,");
    fs::write(campaign.root.join(".storyforge-save.ron"), selected_fixture)
        .expect("the prepared duel should be written");

    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared 2014 two-weapon duel should resume");
    assert!(app.combat_actions().contains(&CombatAction::WeaponStrike));
    assert!(
        !app.combat_actions()
            .contains(&CombatAction::WeaponStrikeWithOffhand)
    );

    let main_attack_index = app
        .combat_actions()
        .iter()
        .position(|action| *action == CombatAction::WeaponStrike)
        .expect("the main Light-weapon Attack should be available");
    let event_start = app.engine.state().event_log.len();
    assert!(app.transcript_select(main_attack_index));
    let main_events = &app.engine.state().event_log[event_start..];
    assert!(main_events.contains(&GameEvent::CombatOffhandAttackOffered));
    assert_eq!(
        app.combat_actions(),
        vec![CombatAction::WeaponStrikeWithOffhand, CombatAction::EndTurn,]
    );

    app.persist_save()
        .expect("the pending offhand choice should be saved");
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the pending offhand choice should resume");
    assert_eq!(
        resumed.combat_actions(),
        vec![CombatAction::WeaponStrikeWithOffhand, CombatAction::EndTurn,]
    );

    let event_start = resumed.engine.state().event_log.len();
    assert!(resumed.transcript_select(0));
    assert!(
        resumed.engine.state().event_log[event_start..]
            .contains(&GameEvent::CombatOffhandAttackStarted),
        "selection should start the offhand attack; events: {:?}; message: {:?}",
        &resumed.engine.state().event_log[event_start..],
        resumed.creation_message
    );
    let combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel should remain saved after the offhand attack");
    assert!(
        combat.bonus_action_used && !combat.pending_offhand_attack,
        "offhand resolution should spend the bonus action and close the prompt: {combat:?}"
    );

    resumed
        .persist_save()
        .expect("the resolved offhand attack should be saved");
    let final_resume = App::load_campaign_mode(final_campaign, CampaignLaunchMode::Load)
        .expect("the resolved duel should resume");
    assert!(
        final_resume
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.bonus_action_used && !combat.pending_offhand_attack)
    );
}
