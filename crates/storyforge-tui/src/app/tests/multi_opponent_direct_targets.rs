//! Stable-ID selection and resume coverage for direct unarmed strikes.

use storyforge_core::{
    CombatAction, CombatState, CombatTarget, DiceGroup, DiceRollRequest, DuelCreatureKind,
    DuelOpponent, DuelOpponentAttack, DuelOpponentDefinition, GameEvent, OpponentId, RollMode,
};

use crate::action::UiAction;

use super::super::{CampaignLaunchMode, Focus};
use super::{App, campaign_engine, level_up_fixture_for_class};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the direct-target UI flow and its save/resume assertions form one scenario"
)]
fn tab_targets_an_unarmed_strike_at_a_stable_additional_opponent_and_resumes() {
    let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.willpower", None);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    let mut state = app.engine.state().clone();
    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find_map(|choice| choice.combat.clone())
        .expect("the Academy should define a duel setup");
    setup.enemy_hp = 1_000;
    setup.enemy_ac = 1;
    setup.victory_target = None;
    if let Some(opponent) = setup.opponent.as_mut() {
        opponent.distance_feet = 5;
        opponent.kind = DuelCreatureKind::Living;
    }
    let additional_id = OpponentId(73);
    setup.additional_opponents = vec![practice_opponent(additional_id)];
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(1_000));
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    let selected_choice = app
        .combat_actions()
        .iter()
        .position(|action| *action == CombatAction::UnarmedStrike)
        .expect("a reachable unarmed strike should be available");
    let mut state = app.engine.state().clone();
    state.selected_choice = selected_choice;
    let campaign = app.campaign.as_ref().expect("campaign remains loaded");
    app.engine = campaign_engine(state, campaign).expect("the selected combat choice should load");
    app.focus = Focus::Actions;
    app.settings.confirm_combat_actions = false;

    assert_eq!(
        app.engine.duel_unarmed_strike_targets(),
        vec![
            CombatTarget::Enemy,
            CombatTarget::AdditionalOpponent(additional_id)
        ]
    );
    app.update(UiAction::CycleSelectionMode);
    assert_eq!(
        app.combat_action_target,
        CombatTarget::AdditionalOpponent(additional_id)
    );
    assert!(
        app.creation_message
            .as_deref()
            .is_some_and(|message| message.contains("Second training shade"))
    );

    app.update(UiAction::Confirm);
    let combat = app
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the encounter should remain active");
    let additional = combat
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == additional_id)
        .expect("the stable target should remain in the roster");
    assert!(
        additional.hit_points < 1_000,
        "the selected target should take damage: {:#?}",
        app.engine.state().event_log
    );
    assert_eq!(
        combat.enemy_hp, 1_000,
        "the primary opponent should be untouched"
    );
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::CombatAttackResolved {
            attacker: storyforge_core::CombatActor::Player,
            target: Some(CombatTarget::AdditionalOpponent(id)),
            hit: true,
            ..
        } if *id == additional_id
    )));
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::CombatDamageApplied {
            target: CombatTarget::AdditionalOpponent(id),
            ..
        } if *id == additional_id
    )));
    let additional_hit_points = additional.hit_points;

    app.persist_save().expect("the targeted strike should save");
    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root = save_dir.clone();
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the targeted opponent's HP should resume");
    let resumed_combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("combat should resume");
    let resumed_additional = resumed_combat
        .additional_opponents
        .iter()
        .find(|opponent| opponent.id == additional_id)
        .expect("the saved stable target should resume");
    assert_eq!(resumed_additional.hit_points, additional_hit_points);
    assert_eq!(resumed_combat.enemy_hp, 1_000);

    std::fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

fn practice_opponent(id: OpponentId) -> DuelOpponentDefinition {
    DuelOpponentDefinition {
        id,
        name: "Second training shade".to_owned(),
        hit_points: 1_000,
        armor_class: 1,
        attack: DuelOpponentAttack {
            attack_bonus: 0,
            damage: DiceRollRequest {
                label: "shade damage".to_owned(),
                dice: vec![DiceGroup { count: 1, sides: 4 }],
                modifier: 0,
                mode: RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
        },
        movement_speed_feet: 5,
        attack_range_feet: 5,
        position_feet: 5,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 5,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: Some(storyforge_core::CreatureSize::Medium),
            on_ground: Some(true),
            wearing_shoes: None,
        },
        saving_throw_modifiers: std::collections::BTreeMap::new(),
    }
}
