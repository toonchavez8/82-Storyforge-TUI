//! Spellbook coverage for area damage and forced movement against added foes.

use std::{
    fs,
    path::{Path, PathBuf},
};

use storyforge_core::{
    BattlefieldActor, CharacterResource, CombatCondition, CombatState, CombatTarget, ContentId,
    DiceGroup, DiceRollRequest, DuelCreatureKind, DuelOpponent, DuelOpponentAttack,
    DuelOpponentDefinition, GameCommand, GameEvent, OpponentId, RollMode, SpellEffectApplication,
    SpellSlotState,
};

use crate::action::UiAction;

use super::super::{CampaignLaunchMode, Focus};
use super::{App, assert_terminal_contains, campaign_engine, level_up_fixture_for_class};

#[test]
fn spellbook_expulso_pushes_an_additional_opponent_and_resumes_its_position() {
    let (mut app, save_dir, spell, additional_id) =
        area_spell_app("ww.spell.expulso", "core.ability.constitution", None);
    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Expulso should appear in the spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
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
        .expect("the resolved Expulso cast should be recorded");
    let [SpellEffectApplication::Area { targets, .. }] = cast.applications.as_slice() else {
        panic!("Expulso should record its affected combatants");
    };
    let center = targets
        .iter()
        .find(|target| target.target == CombatTarget::Enemy)
        .expect("the primary opponent should be the area center");
    assert!(
        center.push.is_none(),
        "the center target must not push itself"
    );
    let additional = targets
        .iter()
        .find(|target| target.target == CombatTarget::AdditionalOpponent(additional_id))
        .expect("the additional opponent should be inside the radius");
    assert!(matches!(
        additional.effects.as_slice(),
        [SpellEffectApplication::SavingThrow { success: false, .. }]
    ));
    assert_eq!(
        additional.push,
        Some(storyforge_core::AreaPushApplication {
            pushed_feet: 10,
            previous_distance_feet: 25,
            current_distance_feet: 15,
        })
    );
    assert_eq!(
        app.engine
            .state()
            .combat
            .as_ref()
            .expect("the duel should remain active")
            .setup
            .additional_opponents[0]
            .position_feet,
        15
    );

    app.persist_save().expect("the area cast should save");
    let pack = academy_pack_path();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the pushed additional opponent should resume");
    let resumed_combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the resumed duel should remain active");
    assert_eq!(
        resumed_combat.setup.additional_opponents[0].position_feet,
        15
    );
    fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

#[test]
fn spellbook_foresight_replaces_a_visible_additional_opponents_save_and_resumes() {
    let (mut app, save_dir, spell, additional_id) =
        area_spell_app("ww.spell.incarcerous", "core.ability.strength", None);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    let mut state = app.engine.state().clone();
    state
        .combat
        .as_mut()
        .expect("the fixture should have a duel")
        .setup
        .additional_opponents[0]
        .saving_throw_modifiers
        .insert(
            ContentId::new("core.ability.strength").expect("valid ability ID"),
            20,
        );
    grant_foresight(&mut state);
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Incarcerous should appear in the spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_can_cycle_cast_target());
    app.update(UiAction::CycleSelectionMode);
    assert_eq!(
        app.spellbook_cast_target,
        CombatTarget::AdditionalOpponent(additional_id)
    );
    assert!(
        app.spellbook_cast_preview_text()
            .is_some_and(|preview| preview.contains("Foresight 1=20, 2=3"))
    );

    app.update(UiAction::UseForesight(0));

    let cast = app
        .engine
        .state()
        .event_log
        .iter()
        .find_map(|event| match event {
            GameEvent::TargetedSpellCast(cast)
                if cast.target == CombatTarget::AdditionalOpponent(additional_id) =>
            {
                Some(cast)
            }
            _ => None,
        })
        .expect("the spell should resolve against the selected additional opponent");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::SavingThrow { roll, success: true, .. }]
            if roll.dice[0].value == 20
    ));
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::ForesightSpellRollUsed { index: 0, roll } if roll.dice[0].value == 20
    )));
    assert_eq!(app.engine.state().foresight_rolls, [3]);

    app.persist_save().expect("the Foresight cast should save");
    let pack = academy_pack_path();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the additional-opponent save should resume");
    assert_eq!(resumed.engine.state().foresight_rolls, [3]);
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == additional_id && opponent.hit_points > 0)
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

#[test]
fn additional_opponent_attack_foresight_prompt_resumes_from_a_saved_turn() {
    let (mut app, save_dir, additional_id) = additional_opponent_attack_app(None);
    let offered = app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    assert!(
        offered.iter().any(|event| matches!(
            event,
            GameEvent::CombatAdditionalOpponentForesightOffered { pending }
                if pending.attacker == additional_id
        )),
        "the additional opponent should pause before rolling: {offered:#?}"
    );
    assert_terminal_contains(&app, "FORESIGHT: Second training shade is about to attack.");
    app.persist_save().expect("the pending attack should save");

    let pack = academy_pack_path();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root.clone_from(&save_dir);
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the pending Foresight choice should resume");
    resumed.focus = Focus::Actions;
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .pending_additional_opponent_foresight
                    .as_ref()
                    .is_some_and(|pending| {
                        pending.attacker == additional_id && pending.target_ac > 0
                    })
            })
    );
    assert_terminal_contains(&resumed, "[1-3] Use stored roll");

    resumed.update(UiAction::UseOpponentForesight(0));
    assert!(
        resumed
            .engine
            .state()
            .event_log
            .iter()
            .any(|event| matches!(
                event,
                GameEvent::ForesightAdditionalOpponentAttackChosen {
                    attacker,
                    roll_index: 0
                } if *attacker == additional_id
            ))
    );
    assert!(resumed.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::ForesightCombatRollUsed { index: 0, roll }
            if roll.request.label == "Second training shade attack" && roll.dice[0].value == 20
    )));
    assert_eq!(resumed.engine.state().foresight_rolls, [3]);
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.pending_additional_opponent_foresight.is_none()
                    && combat.foresight_used_round.is_some()
            })
    );

    resumed
        .persist_save()
        .expect("the resolved attack should save");
    let mut saved_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    saved_campaign.root.clone_from(&save_dir);
    let restored = App::load_campaign_mode(saved_campaign, CampaignLaunchMode::Load)
        .expect("the resolved attack should resume");
    assert_eq!(restored.engine.state().foresight_rolls, [3]);
    assert!(
        restored
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| { combat.pending_additional_opponent_foresight.is_none() })
    );

    fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

#[test]
fn additional_opponent_attack_foresight_can_be_declined_for_a_normal_roll() {
    let (mut app, save_dir, _) = additional_opponent_attack_app(None);
    app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    app.focus = Focus::Actions;
    assert!(
        app.engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| combat.pending_additional_opponent_foresight.is_some())
    );

    app.update(UiAction::Confirm);

    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::DiceRolled { roll }
            if roll.request.label == "Second training shade attack"
    )));
    assert!(!app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::ForesightAdditionalOpponentAttackChosen { .. }
    )));
    assert_eq!(app.engine.state().foresight_rolls, [20, 3]);
    assert!(
        app.engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| { combat.pending_additional_opponent_foresight.is_none() })
    );

    fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

#[test]
fn additional_opponent_condition_foresight_prompt_resumes_from_a_saved_turn() {
    let (mut app, save_dir, additional_id) = additional_opponent_condition_app(None);
    let offered = app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    assert!(offered.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
            if pending.attacker == additional_id
    )));
    assert_terminal_contains(
        &app,
        "FORESIGHT: Second training shade is making a Unconscious save.",
    );
    assert_terminal_contains(&app, "[1-3] Use stored d20  [Enter/Esc] Roll normally");
    assert_terminal_contains(&app, "Foresight 2 = 3");
    app.persist_save().expect("the pending save should persist");

    let pack = academy_pack_path();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root.clone_from(&save_dir);
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the pending save should resume");
    resumed.focus = Focus::Actions;
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .pending_additional_opponent_condition_foresight
                    .as_ref()
                    .is_some_and(|pending| {
                        pending.attacker == additional_id
                            && pending.timing == storyforge_core::ConditionSaveTiming::SpendAction
                    })
            })
    );

    resumed.update(UiAction::UseForesight(0));
    assert_additional_opponent_condition_save_resolved(&resumed, additional_id);

    resumed
        .persist_save()
        .expect("the resolved save should persist");
    let mut saved_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    saved_campaign.root.clone_from(&save_dir);
    let restored = App::load_campaign_mode(saved_campaign, CampaignLaunchMode::Load)
        .expect("the resolved response should resume");
    assert_eq!(restored.engine.state().foresight_rolls, [3]);
    assert!(
        restored
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .pending_additional_opponent_condition_foresight
                    .is_none()
            })
    );
    fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

#[test]
fn movement_condition_foresight_prompt_resumes_without_repeating_movement() {
    let (mut app, save_dir, additional_id) = additional_opponent_movement_condition_app(None);
    let offered = app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    assert!(offered.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
            if pending.attacker == additional_id && pending.movement_trigger.is_some()
    )));
    assert!(offered.iter().any(|event| matches!(
        event,
        GameEvent::CombatOpponentMoved { opponent, .. } if *opponent == additional_id
    )));
    assert_terminal_contains(
        &app,
        "FORESIGHT: Second training shade is making a Locomotor Mortis save.",
    );
    assert_terminal_contains(&app, "Dexterity vs DC 10.");
    app.persist_save()
        .expect("the movement prompt should persist");

    let pack = academy_pack_path();
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root.clone_from(&save_dir);
    let mut resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the movement prompt should resume");
    resumed.focus = Focus::Actions;
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .pending_additional_opponent_condition_foresight
                    .as_ref()
                    .is_some_and(|pending| {
                        pending.attacker == additional_id && pending.movement_trigger.is_some()
                    })
                    && combat.movement_condition_opponent == Some(additional_id)
            })
    );
    assert_terminal_contains(&resumed, "[1-3] Use stored d20  [Enter/Esc] Roll normally");

    resumed.update(UiAction::UseForesight(0));
    assert!(
        resumed
            .engine
            .state()
            .event_log
            .iter()
            .any(|event| matches!(
                event,
                GameEvent::CombatConditionMovementSaveResolved {
                    target: CombatTarget::AdditionalOpponent(target),
                    success: true,
                    ..
                } if *target == additional_id
            ))
    );
    assert_eq!(
        resumed
            .engine
            .state()
            .event_log
            .iter()
            .filter(|event| matches!(event, GameEvent::CombatOpponentMoved { opponent, .. } if *opponent == additional_id))
            .count(),
        1,
        "resolving Foresight must not repeat the saved move"
    );
    assert!(
        resumed
            .engine
            .state()
            .event_log
            .iter()
            .any(|event| matches!(
                event,
                GameEvent::CombatAdditionalOpponentMovementEffectsCompleted { opponent }
                    if *opponent == additional_id
            ))
    );
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat
                    .pending_additional_opponent_condition_foresight
                    .is_none()
                    && combat.movement_condition_opponent.is_none()
            })
    );
    fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

fn assert_additional_opponent_condition_save_resolved(app: &App, additional_id: OpponentId) {
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::ForesightAdditionalOpponentConditionSaveChosen {
            attacker,
            roll_index: 0
        } if *attacker == additional_id
    )));
    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::CombatConditionSaveResolved {
            target: CombatTarget::AdditionalOpponent(target),
            success: true,
            ..
        } if *target == additional_id
    )));
    assert_eq!(app.engine.state().foresight_rolls, [3]);
    assert!(app.engine.state().combat.as_ref().is_some_and(|combat| {
        combat
            .pending_additional_opponent_condition_foresight
            .is_none()
    }));
}

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_expulso_additional_opponent_terminal_fixture() {
    prepare_area_spell_terminal_fixture(
        "ww.spell.expulso",
        "core.ability.constitution",
        "STORYFORGE_EXPULSO_PLAYTEST_DESTINATION",
        "expulso-additional-opponent-playtest",
        "Expulso",
    );
}

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_confringo_additional_opponent_terminal_fixture() {
    prepare_area_spell_terminal_fixture(
        "ww.spell.confringo",
        "core.ability.dexterity",
        "STORYFORGE_CONFRINGO_PLAYTEST_DESTINATION",
        "confringo-additional-opponent-playtest",
        "Confringo",
    );
}

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_foresight_additional_opponent_terminal_fixture() {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination = std::env::var_os("STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_DESTINATION")
        .map(PathBuf::from)
        .map_or_else(
            || project_root.join("target/foresight-additional-opponent-playtest"),
            |path| {
                if path.is_absolute() {
                    path
                } else {
                    project_root.join(path)
                }
            },
        );
    assert!(
        !destination.exists(),
        "choose a new playtest destination to preserve existing saves"
    );
    copy_directory(&source_pack, &destination)
        .expect("the isolated Academy playtest copy should be created");

    let (mut app, temporary_save_dir, _, _) = area_spell_app(
        "ww.spell.incarcerous",
        "core.ability.strength",
        Some(&destination),
    );
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    let mut state = app.engine.state().clone();
    state
        .combat
        .as_mut()
        .expect("the fixture should have a duel")
        .setup
        .additional_opponents[0]
        .saving_throw_modifiers
        .insert(
            ContentId::new("core.ability.strength").expect("valid ability ID"),
            20,
        );
    grant_foresight(&mut state);
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    app.persist_save()
        .expect("the prepared encounter should save into its isolated copy");
    fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary test save should be removed after exporting the copy");

    println!(
        "Prepared the additional-opponent Foresight playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
}

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_foresight_additional_opponent_attack_terminal_fixture() {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination =
        std::env::var_os("STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_ATTACK_PLAYTEST_DESTINATION")
            .map_or_else(
                || project_root.join("target/foresight-additional-opponent-attack-playtest"),
                PathBuf::from,
            );
    assert!(
        !destination.exists(),
        "choose a new playtest destination to preserve existing saves"
    );
    copy_directory(&source_pack, &destination)
        .expect("the isolated Academy playtest copy should be created");

    let (mut app, temporary_save_dir, _) = additional_opponent_attack_app(Some(&destination));
    app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    assert!(
        app.engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| { combat.pending_additional_opponent_foresight.is_some() })
    );
    app.persist_save()
        .expect("the prepared attack prompt should save into its isolated copy");
    fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary test save should be removed after exporting the copy");
    println!(
        "Prepared the additional-opponent Foresight attack playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
}

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_foresight_additional_opponent_condition_terminal_fixture() {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination =
        std::env::var_os("STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_CONDITION_PLAYTEST_DESTINATION")
            .map_or_else(
                || project_root.join("target/foresight-additional-opponent-condition-playtest"),
                PathBuf::from,
            );
    assert!(
        !destination.exists(),
        "choose a new playtest destination to preserve existing saves"
    );
    copy_directory(&source_pack, &destination)
        .expect("the isolated Academy playtest copy should be created");

    let (mut app, temporary_save_dir, _) = additional_opponent_condition_app(Some(&destination));
    let offered = app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    assert!(offered.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { .. }
    )));
    app.persist_save()
        .expect("the prepared condition prompt should save into its isolated copy");
    fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary test save should be removed after exporting the copy");
    println!(
        "Prepared the additional-opponent condition Foresight playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
}

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_foresight_additional_opponent_movement_terminal_fixture() {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination =
        std::env::var_os("STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_MOVEMENT_PLAYTEST_DESTINATION")
            .map(PathBuf::from)
            .map_or_else(
                || project_root.join("target/foresight-additional-opponent-movement-playtest"),
                |path| {
                    if path.is_absolute() {
                        path
                    } else {
                        project_root.join(path)
                    }
                },
            );
    assert!(
        !destination.exists(),
        "choose a new playtest destination to preserve existing saves"
    );
    copy_directory(&source_pack, &destination)
        .expect("the isolated Academy playtest copy should be created");
    let (mut app, temporary_save_dir, additional_id) =
        additional_opponent_movement_condition_app(Some(&destination));
    let offered = app.engine.dispatch(GameCommand::CombatAction {
        action: storyforge_core::CombatAction::EndTurn,
    });
    app.sync_character_from_engine();
    assert!(offered.iter().any(|event| matches!(
        event,
        GameEvent::CombatAdditionalOpponentConditionForesightOffered { pending }
            if pending.attacker == additional_id && pending.movement_trigger.is_some()
    )));
    app.persist_save()
        .expect("the prepared movement prompt should save into its isolated copy");
    fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary test save should be removed after exporting the copy");
    println!(
        "Prepared the additional-opponent movement Foresight playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
}

/// Builds an isolated Academy copy with the requested area spell encounter.
fn prepare_area_spell_terminal_fixture(
    spell_id: &str,
    save_ability_id: &str,
    destination_env: &str,
    default_directory: &str,
    spell_name: &str,
) {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination = std::env::var_os(destination_env)
        .map(PathBuf::from)
        .map_or_else(
            || project_root.join("target").join(default_directory),
            |path| {
                if path.is_absolute() {
                    path
                } else {
                    project_root.join(path)
                }
            },
        );
    assert!(
        !destination.exists(),
        "choose a new playtest destination because this fixture already exists"
    );
    copy_directory(&source_pack, &destination)
        .expect("the isolated Academy playtest copy should be created");

    let (app, temporary_save_dir, _, _) =
        area_spell_app(spell_id, save_ability_id, Some(&destination));
    app.persist_save()
        .expect("the prepared encounter should be saved into its isolated copy");
    fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary test save should be removed after exporting the copy");

    println!(
        "Prepared an isolated {spell_name} additional-opponent playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
}

/// Builds the same deterministic spellbook encounter for tests and terminal setup.
fn area_spell_app(
    spell_id: &str,
    save_ability_id: &str,
    save_root: Option<&Path>,
) -> (App, PathBuf, ContentId, OpponentId) {
    let (mut app, save_dir) = level_up_fixture_for_class(5, "ww.casting.willpower", None);
    let mut campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    if let Some(root) = save_root {
        campaign.root = root.to_path_buf();
    }
    let spell = ContentId::new(spell_id).expect("valid spell ID");
    let save_ability = ContentId::new(save_ability_id).expect("valid ability ID");
    let mut state = app.engine.state().clone();
    let character = state
        .character
        .as_mut()
        .expect("the fixture should have a character");
    character.spellcasting.known_spells.push(spell.clone());
    character.spellcasting.slots.insert(
        3,
        CharacterResource {
            current: 1,
            maximum: 1,
        },
    );

    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice-ring")
        .and_then(|choice| choice.combat.clone())
        .expect("the Academy should define a practice duel");
    setup.enemy_hp = 1_000;
    setup.victory_target = None;
    setup
        .enemy_saving_throw_modifiers
        .insert(save_ability.clone(), -20);
    setup.opponent = Some(DuelOpponent {
        kind: DuelCreatureKind::Living,
        distance_feet: 30,
        visible: true,
        hostile: true,
        attracted_to_character: false,
        magical_resistance: false,
        size: None,
        on_ground: None,
        wearing_shoes: None,
    });
    let additional_id = OpponentId(73);
    setup.additional_opponents = vec![DuelOpponentDefinition {
        id: additional_id,
        name: "Second training shade".to_owned(),
        hit_points: 1_000,
        armor_class: 10,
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
        position_feet: 25,
        targeting: DuelOpponent {
            kind: DuelCreatureKind::Living,
            distance_feet: 25,
            visible: true,
            hostile: true,
            attracted_to_character: false,
            magical_resistance: false,
            size: None,
            on_ground: None,
            wearing_shoes: None,
        },
        saving_throw_modifiers: [(save_ability, -20)].into(),
        identical_to: None,
    }];
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(1_000));
    let player = state
        .player_character
        .as_mut()
        .expect("the fixture should have player-facing character data");
    player.level = 5;
    player.spellcasting.known_spells.push(spell.clone());
    player.spellcasting.slots[2] = SpellSlotState {
        remaining: 1,
        maximum: 1,
    };
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    (app, save_dir, spell, additional_id)
}

/// Adds the authored W&W feature and an already-recorded pool to a test state.
fn grant_foresight(state: &mut storyforge_core::GameState) {
    state
        .character
        .as_mut()
        .expect("the fixture should have a character")
        .features
        .insert(
            ContentId::new("ww.feature.school.divination.foresight").expect("valid feature ID"),
        );
    state.foresight_rolls = vec![20, 3];
}

fn additional_opponent_attack_app(save_root: Option<&Path>) -> (App, PathBuf, OpponentId) {
    let (mut app, save_dir, _, additional_id) =
        area_spell_app("ww.spell.incarcerous", "core.ability.strength", save_root);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should load");
    let mut state = app.engine.state().clone();
    let combat = state
        .combat
        .as_mut()
        .expect("the fixture should have a duel");
    combat.setup.enemy_attack_bonus = -20;
    combat.bonus_action_used = true;
    let attacker = combat
        .setup
        .additional_opponents
        .iter_mut()
        .find(|opponent| opponent.id == additional_id)
        .expect("the fixture should have the added opponent");
    attacker.position_feet = 5;
    attacker.targeting.distance_feet = 5;
    if let Some(battlefield) = combat.battlefield.as_mut() {
        battlefield
            .positions
            .insert(BattlefieldActor::AdditionalOpponent(additional_id), 5);
    }
    grant_foresight(&mut state);
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    (app, save_dir, additional_id)
}

fn additional_opponent_condition_app(save_root: Option<&Path>) -> (App, PathBuf, OpponentId) {
    let (mut app, save_dir, additional_id) = additional_opponent_attack_app(save_root);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should load");
    let mut state = app.engine.state().clone();
    let combat = state
        .combat
        .as_mut()
        .expect("the fixture should have a duel");
    let wisdom = ContentId::new("core.ability.wisdom").expect("valid ability ID");
    let opponent = combat
        .setup
        .additional_opponents
        .iter_mut()
        .find(|opponent| opponent.id == additional_id)
        .expect("the fixture should have the added opponent");
    opponent.saving_throw_modifiers.insert(wisdom.clone(), 0);
    combat.conditions.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::AdditionalOpponent(additional_id),
        condition: ContentId::new("ww.condition.unconscious").expect("valid condition ID"),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 3,
        ends_on_save: Some(wisdom),
        save_timing: storyforge_core::ConditionSaveTiming::SpendAction,
        save_dc: Some(10),
        pending_damage: None,
        sustained_cast: None,
    });
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    (app, save_dir, additional_id)
}

fn additional_opponent_movement_condition_app(
    save_root: Option<&Path>,
) -> (App, PathBuf, OpponentId) {
    let (mut app, save_dir, additional_id) = additional_opponent_attack_app(save_root);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should load");
    let mut state = app.engine.state().clone();
    let combat = state
        .combat
        .as_mut()
        .expect("the fixture should have a duel");
    let dexterity = ContentId::new("core.ability.dexterity").expect("valid ability ID");
    let opponent = combat
        .setup
        .additional_opponents
        .iter_mut()
        .find(|opponent| opponent.id == additional_id)
        .expect("the fixture should have the added opponent");
    opponent.position_feet = 35;
    opponent.movement_speed_feet = 25;
    opponent.targeting.distance_feet = 35;
    opponent.saving_throw_modifiers.insert(dexterity, 0);
    if let Some(battlefield) = combat.battlefield.as_mut() {
        battlefield
            .positions
            .insert(BattlefieldActor::AdditionalOpponent(additional_id), 35);
    }
    combat.conditions.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::AdditionalOpponent(additional_id),
        condition: ContentId::new("ww.condition.locomotor-mortis").expect("valid condition ID"),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 10,
        ends_on_save: None,
        save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
        save_dc: Some(10),
        pending_damage: None,
        sustained_cast: None,
    });
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    (app, save_dir, additional_id)
}

fn academy_pack_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo")
}

/// Copies authored content while keeping the source campaign untouched.
fn copy_directory(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let entry_destination = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_directory(&entry.path(), &entry_destination)?;
        } else {
            fs::copy(entry.path(), entry_destination)?;
        }
    }
    Ok(())
}
