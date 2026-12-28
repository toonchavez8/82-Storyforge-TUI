//! Save and resume coverage for the 2024 Topple mastery.

use std::{fs, path::Path};

use storyforge_core::{CombatAction, CombatTarget, GameCommand, GameEvent};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
fn saved_topple_duel_keeps_the_prone_condition_after_resume() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2024-wizard-chain-lightning.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the combat fixture should be readable");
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

    let selected_fixture = fixture
        .replace(
            "selections: {},",
            "selections: { \"srd2024.category.weapon-mastery\": [\"srd2024.option.mastery-maul\"] },",
        )
        .replace("Skill: [", "Weapon: [\"srd2024.proficiency.martial\"], Skill: [")
        .replace(
            "unique_items: {},",
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2024.item.maul\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 2,")
        .replace("weapon: None,", "weapon: Some((1)),")
        .replace("distance_feet: 30,", "distance_feet: 5,")
        .replace("enemy_ac: 11,", "enemy_ac: 5,");

    fs::write(campaign.root.join(".storyforge-save.ron"), selected_fixture)
        .expect("the prepared Topple save should be written");
    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared duel should resume");
    let terminal_action_available = app.engine.duel_weapon_strike_available()
        && app.combat_actions().contains(&CombatAction::WeaponStrike);
    let events = app.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });

    assert!(terminal_action_available);
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponMasteryToppleResolved {
            slot: storyforge_core::EquipmentSlot::Weapon,
            dc: 12,
            success: false,
            condition: Some(condition),
            ..
        } if condition.target == CombatTarget::Enemy
            && condition.condition.as_str() == "srd2024.condition.prone"
    )));
    assert!(app.engine.state().combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Enemy
                && condition.condition.as_str() == "srd2024.condition.prone"
        })
    }));

    app.persist_save().expect("the Topple duel should save");
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Topple duel should resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.conditions.iter().any(|condition| {
                    condition.target == CombatTarget::Enemy
                        && condition.condition.as_str() == "srd2024.condition.prone"
                })
            })
    );
}
