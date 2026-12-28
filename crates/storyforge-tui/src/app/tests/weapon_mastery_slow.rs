use std::{fs, path::Path};

use storyforge_core::{CombatAction, CombatActor, GameCommand, GameEvent};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
fn saved_slow_duel_offers_weapon_strike_in_the_terminal_action_list() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let app = App::load_new_pack(&pack).expect("the 2024 Wizard campaign should load");
    let mut campaign = app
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
    let mut save_text =
        fs::read_to_string(fixture_path).expect("the saved combat fixture should be readable");

    // Mirror the disposable playtest setup so this checks the real resume path.
    save_text = save_text
        .replace(
            "selections: {},",
            "selections: { \"srd2024.category.weapon-mastery\": [\"srd2024.option.mastery-longbow\"] },",
        )
        .replace("Skill: [", "Weapon: [\"srd2024.proficiency.martial\"], Skill: [")
        .replace(
            "unique_items: {},",
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2024.item.longbow\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 2,")
        .replace("weapon: None,", "weapon: Some((1)),")
        .replace("enemy_ac: 11,", "enemy_ac: 5,")
        .replace("rng_seed: 1,", "rng_seed: 16,");
    fs::write(campaign.root.join(".storyforge-save.ron"), save_text)
        .expect("the prepared save should be written");
    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared campaign should resume");

    assert!(
        app.engine.duel_weapon_strike_available(),
        "the equipped Longbow should be usable at the fixture's 30-foot range"
    );
    assert!(
        app.combat_actions().contains(&CombatAction::WeaponStrike),
        "the playable combat action list should include Weapon Strike"
    );

    let events = app.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasterySlowApplied { .. }))
    );
    assert!(events.iter().any(|event| matches!(
        event,
        GameEvent::CombatMoved {
            actor: CombatActor::Enemy,
            previous_distance_feet: 30,
            current_distance_feet: 10,
            ..
        }
    )));

    app.persist_save()
        .expect("the Slow duel should save after the weapon strike");
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Slow duel should resume after its weapon strike");
    assert!(
        resumed
            .engine
            .state()
            .event_log
            .iter()
            .any(|event| matches!(event, GameEvent::CombatWeaponMasterySlowApplied { .. }))
    );
    let combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the resumed save should retain its duel");
    assert_eq!(combat.round, 2, "the resumed duel should reach round two");
    assert_eq!(
        combat.setup.opponent.as_ref().unwrap().distance_feet,
        10,
        "the saved opponent position should preserve the slower approach"
    );
}
