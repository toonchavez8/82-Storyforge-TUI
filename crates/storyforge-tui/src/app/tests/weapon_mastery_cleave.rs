//! Terminal target selection and save-resume coverage for Cleave.

use std::{fs, path::Path};

use storyforge_content::LoadedCampaign;
use storyforge_core::{
    CombatAction, CombatState, CombatTarget, ContentId, Equipment, GameCommand, GameEvent,
    GameState, ItemQuality, OpponentId, ProficiencyDomain, WeaponMasteryProperty,
};

use crate::action::UiAction;

use super::super::{CampaignLaunchMode, Focus, SaveEnvelope};
use super::{App, campaign_engine, temporary_save_dir};

#[test]
fn terminal_cycles_and_resumes_a_saved_cleave_target_by_stable_id() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let campaign = configured_campaign(&pack, temporary_save_dir());
    let state = cleave_state(&campaign);

    let mut app = App::load_new_pack(&pack).expect("the Wizard campaign should load");
    app.engine =
        campaign_engine(state, &campaign).expect("the synthetic Cleave encounter should build");
    app.campaign = Some(campaign);
    app.focus = Focus::Actions;
    app.settings.confirm_combat_actions = false;

    let attack_events = app.engine.dispatch(GameCommand::CombatAction {
        action: CombatAction::WeaponStrike,
    });
    assert!(
        attack_events.contains(&GameEvent::CombatCleaveAttackOffered {
            source_target: CombatTarget::Enemy,
            weapon: ContentId::new("srd2024.item.greatclub").unwrap(),
            slot: storyforge_core::EquipmentSlot::Weapon,
        })
    );
    assert_eq!(
        app.engine.duel_cleave_attack_targets(),
        vec![
            CombatTarget::AdditionalOpponent(OpponentId(1)),
            CombatTarget::AdditionalOpponent(OpponentId(2)),
        ]
    );

    app.persist_save()
        .expect("the pending Cleave target choice should save");
    let resume_campaign = configured_campaign(&pack, campaign_root(&app));
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the pending Cleave target choice should resume");
    resumed.focus = Focus::Actions;
    resumed.settings.confirm_combat_actions = false;
    assert_eq!(
        resumed.combat_actions(),
        vec![CombatAction::CleaveExtraAttack, CombatAction::EndTurn]
    );

    resumed.update(UiAction::CycleSelectionMode);
    assert_eq!(
        resumed.combat_action_target,
        CombatTarget::AdditionalOpponent(OpponentId(2))
    );
    assert!(
        resumed
            .creation_message
            .as_deref()
            .is_some_and(|message| message.contains("Far training echo"))
    );
    resumed.update(UiAction::Confirm);
    assert!(
        resumed
            .engine
            .state()
            .event_log
            .iter()
            .any(|event| matches!(
                event,
                GameEvent::CombatCleaveAttackStarted {
                    target: CombatTarget::AdditionalOpponent(OpponentId(2)),
                    ..
                }
            ))
    );
    assert_eq!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .unwrap()
            .cleave_used_round,
        Some(1)
    );

    let _ = fs::remove_dir_all(campaign_root(&resumed));
}

fn cleave_state(campaign: &LoadedCampaign) -> GameState {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2024-wizard-chain-lightning.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the combat fixture should be readable");
    let mut envelope: SaveEnvelope = ron::from_str(&fixture).expect("fixture save should parse");
    let state = &mut envelope.payload.game;

    let mastery_category = ContentId::new("srd2024.category.weapon-mastery").unwrap();
    let mastery_option = ContentId::new("srd2024.option.mastery-greatclub").unwrap();
    let simple_proficiency = ContentId::new("srd2024.proficiency.simple").unwrap();
    let greatclub = ContentId::new("srd2024.item.greatclub").unwrap();
    let character = state.character.as_mut().expect("fixture has a character");
    character
        .selections
        .insert(mastery_category, vec![mastery_option]);
    character
        .proficiencies
        .entry(ProficiencyDomain::Weapon)
        .or_default()
        .insert(simple_proficiency);
    character
        .abilities
        .insert(ContentId::new("core.ability.strength").unwrap(), 18);
    character.inventory.push(greatclub.clone());
    if let Some(player) = state.player_character.as_mut() {
        player.abilities.strength = 18;
    }

    let inventory_rules = campaign
        .ruleset
        .inventory_rules()
        .expect("the campaign inventory rules should load");
    state.inventory = storyforge_core::Inventory::new(12);
    let greatclub_instance = state
        .inventory
        .add_unique_item(
            greatclub,
            None,
            ItemQuality::Standard,
            None,
            &inventory_rules,
        )
        .expect("the Greatclub should be added to the fixture");
    state.equipment = Equipment::default();
    state
        .equipment
        .equip(&state.inventory, greatclub_instance, &inventory_rules)
        .expect("the Greatclub should be equipped");

    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice-pair")
        .and_then(|choice| choice.combat.clone())
        .expect("the paired practice encounter should exist");
    setup.enemy_hp = 1_000;
    setup.enemy_ac = 5;
    setup.victory_target = None;
    if let Some(opponent) = setup.opponent.as_mut() {
        opponent.distance_feet = 15;
    }
    setup.movement.as_mut().unwrap().enemy_speed_feet = 0;
    let first = setup
        .additional_opponents
        .first_mut()
        .expect("the pair encounter has one added opponent");
    first.hit_points = 1_000;
    first.position_feet = 10;
    first.targeting.distance_feet = 10;
    let mut second = first.clone();
    second.id = OpponentId(2);
    second.name = "Far training echo".to_owned();
    second.position_feet = 20;
    second.targeting.distance_feet = 20;
    setup.additional_opponents.push(second);
    state.combat = Some(CombatState::from_setup(setup));
    state.selected_choice = 0;
    envelope.payload.game.clone()
}

fn configured_campaign(pack: &Path, root: std::path::PathBuf) -> LoadedCampaign {
    let mut campaign = App::load_new_pack(pack)
        .expect("the Wizard campaign should load")
        .campaign
        .expect("the loaded app should keep its campaign");
    campaign.root = root;
    let greatclub = ContentId::new("srd2024.item.greatclub").unwrap();
    let profile = campaign
        .ruleset
        .catalog
        .items
        .iter_mut()
        .find(|item| item.id == greatclub)
        .and_then(|item| item.weapon_profile.as_mut())
        .expect("the Greatclub should have a weapon profile");
    profile.mastery = Some(WeaponMasteryProperty::Cleave);
    profile.reach_feet = 20;
    campaign
}

fn campaign_root(app: &App) -> std::path::PathBuf {
    app.campaign
        .as_ref()
        .expect("the loaded campaign should remain available")
        .root
        .clone()
}
