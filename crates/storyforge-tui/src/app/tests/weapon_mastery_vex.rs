use std::{fs, path::Path};

use storyforge_core::{CombatAction, CombatTarget, GameCommand, GameEvent, RollMode};

use super::super::{App, CampaignLaunchMode};
use super::temporary_save_dir;

#[test]
fn saved_vex_duel_grants_advantage_on_the_next_attack_after_resume() {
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
    let mut save_text =
        fs::read_to_string(fixture_path).expect("the saved combat fixture should be readable");

    save_text = save_text
        .replace(
            "selections: {},",
            "selections: { \"srd2024.category.weapon-mastery\": [\"srd2024.option.mastery-rapier\"] },",
        )
        .replace("Skill: [", "Weapon: [\"srd2024.proficiency.martial\"], Skill: [")
        .replace(
            "unique_items: {},",
            "unique_items: {(1): (instance_id: (1), definition_id: \"srd2024.item.rapier\", charges: None, quality: Standard, custom_name: None)},",
        )
        .replace("next_instance_id: 1,", "next_instance_id: 2,")
        .replace("weapon: None,", "weapon: Some((1)),")
        .replace("distance_feet: 30,", "distance_feet: 5,")
        .replace("enemy_ac: 11,", "enemy_ac: 5,")
        .replace("rng_seed: 1,", "rng_seed: 16,");
    fs::write(campaign.root.join(".storyforge-save.ron"), save_text)
        .expect("the prepared save should be written");
    let mut app = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the prepared campaign should resume");

    assert!(app.engine.duel_weapon_strike_available());
    assert!(app.combat_actions().contains(&CombatAction::WeaponStrike));
    let first_attack = app.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    assert!(first_attack.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponMasteryVexApplied { condition, .. }
            if condition.target == CombatTarget::Player
                && condition.condition.as_str() == "srd2024.condition.vex"
    )));
    assert!(app.engine.state().combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Player
                && condition.condition.as_str() == "srd2024.condition.vex"
                && condition.rounds_remaining > 0
        })
    }));

    app.persist_save()
        .expect("the Vex condition should be saved between turns");
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the Vex duel should resume with its pending benefit");
    assert!(resumed.engine.duel_weapon_strike_available());

    let next_attack = resumed.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    let attack_roll = next_attack.iter().find_map(|event| match event {
        GameEvent::DiceRolled { roll } if roll.request.label == "Weapon strike attack" => {
            Some(roll)
        }
        _ => None,
    });
    assert_eq!(
        attack_roll.map(|roll| roll.request.mode),
        Some(RollMode::Advantage),
        "the next attack after resume should receive Vex Advantage"
    );
    assert!(next_attack.iter().any(|event| matches!(
        event,
        GameEvent::CombatWeaponMasteryVexApplied { condition, .. }
            if condition.condition.as_str() == "srd2024.condition.vex"
    )));
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.conditions.iter().any(|condition| {
                    condition.target == CombatTarget::Player
                        && condition.condition.as_str() == "srd2024.condition.vex"
                })
            })
    );
}
