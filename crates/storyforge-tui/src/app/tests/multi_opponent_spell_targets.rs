//! Stable-ID target selection and save/resume coverage for spellbook casts.

use storyforge_core::{
    CombatCondition, CombatState, CombatTarget, ConditionSaveTiming, ContentId, DiceGroup,
    DiceRollRequest, DuelCreatureKind, DuelOpponent, DuelOpponentAttack, DuelOpponentDefinition,
    GameEvent, OpponentId, RollMode,
};

use crate::action::UiAction;

use super::super::CampaignLaunchMode;
use super::{App, campaign_engine, level_up_fixture_for_class};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "this integration test follows target selection, casting, and save resume"
)]
fn spellbook_cycles_to_and_casts_at_a_stable_additional_opponent() {
    let (mut app, save_dir) = level_up_fixture_for_class(1, "ww.casting.willpower", None);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    let spell_id = ContentId::new("ww.spell.rennervate").expect("valid spell ID");
    let caretaker =
        ContentId::new("ww.feature.school.magizoology.caretaker").expect("valid feature ID");
    let mut state = app.engine.state().clone();
    let character = state
        .character
        .as_mut()
        .expect("the fixture has a character");
    character.features.insert(caretaker);
    if !character.spellcasting.known_spells.contains(&spell_id) {
        character.spellcasting.known_spells.push(spell_id.clone());
    }

    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find_map(|choice| choice.combat.clone())
        .expect("the Academy should define a duel setup");
    setup.enemy_hp = 1_000;
    setup.victory_target = None;
    setup.opponent = Some(DuelOpponent {
        kind: DuelCreatureKind::Beast,
        distance_feet: 10,
        visible: true,
        hostile: true,
        attracted_to_character: false,
        magical_resistance: false,
        size: Some(storyforge_core::CreatureSize::Medium),
        on_ground: Some(true),
        wearing_shoes: None,
    });
    let additional_id = OpponentId(41);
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
        identical_to: None,
    }];
    let mut combat = CombatState::from_setup(setup);
    combat.conditions.push(unconscious(CombatTarget::Enemy));
    combat
        .conditions
        .push(unconscious(CombatTarget::AdditionalOpponent(additional_id)));
    state.combat = Some(combat);
    state.player_character = Some(crate::headless_character(1_000));
    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|spell| spell.id == spell_id)
        .expect("Rennervate should appear in the spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_can_cycle_cast_target());
    assert_eq!(app.spellbook_cast_target, CombatTarget::Enemy);
    assert!(app.engine.spell_target_allows_target_at_level(
        &spell_id,
        CombatTarget::AdditionalOpponent(additional_id),
        1,
    ));

    app.update(UiAction::CycleSelectionMode);

    assert_eq!(
        app.spellbook_cast_target,
        CombatTarget::AdditionalOpponent(additional_id)
    );
    assert_eq!(app.spellbook_cast_target_name(), "Second training shade");
    app.update(UiAction::Confirm);

    assert!(app.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.target == CombatTarget::AdditionalOpponent(additional_id)
    )));
    assert!(app.engine.state().combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::Enemy
                && condition.condition.as_str() == "ww.condition.unconscious"
        }) && !combat.conditions.iter().any(|condition| {
            condition.target == CombatTarget::AdditionalOpponent(additional_id)
                && condition.condition.as_str() == "ww.condition.unconscious"
        })
    }));

    app.persist_save().expect("the targeted spell should save");
    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let mut resume_campaign = App::load_new_pack(&pack)
        .expect("the Academy campaign should reload")
        .campaign
        .expect("the reloaded app should keep its campaign");
    resume_campaign.root = save_dir.clone();
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the added opponent's spell effect should resume");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .is_some_and(|combat| {
                combat.conditions.iter().any(|condition| {
                    condition.target == CombatTarget::Enemy
                        && condition.condition.as_str() == "ww.condition.unconscious"
                }) && !combat.conditions.iter().any(|condition| {
                    condition.target == CombatTarget::AdditionalOpponent(additional_id)
                        && condition.condition.as_str() == "ww.condition.unconscious"
                })
            })
    );

    std::fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}

fn unconscious(target: CombatTarget) -> CombatCondition {
    CombatCondition {
        appearance_description: None,
        target,
        condition: ContentId::new("ww.condition.unconscious").expect("valid condition ID"),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: 5,
        ends_on_save: None,
        save_timing: ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    }
}
