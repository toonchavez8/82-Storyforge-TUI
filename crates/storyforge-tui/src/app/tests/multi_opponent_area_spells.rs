//! Spellbook coverage for area damage and forced movement against added foes.

use storyforge_core::{
    CharacterResource, CombatState, CombatTarget, ContentId, DiceGroup, DiceRollRequest,
    DuelCreatureKind, DuelOpponent, DuelOpponentAttack, DuelOpponentDefinition, GameEvent,
    OpponentId, RollMode, SpellEffectApplication, SpellSlotState,
};

use crate::action::UiAction;

use super::super::CampaignLaunchMode;
use super::{App, campaign_engine, level_up_fixture_for_class};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the spellbook cast, area result, and resumed opponent position form one scenario"
)]
fn spellbook_expulso_pushes_an_additional_opponent_and_resumes_its_position() {
    let (mut app, save_dir) = level_up_fixture_for_class(5, "ww.casting.willpower", None);
    let campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    let spell = ContentId::new("ww.spell.expulso").expect("valid spell ID");
    let constitution = ContentId::new("core.ability.constitution").expect("valid ability ID");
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
        .insert(constitution.clone(), -20);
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
        saving_throw_modifiers: [(constitution, -20)].into(),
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
    let pack =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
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
    std::fs::remove_dir_all(save_dir).expect("the temporary save should be removed");
}
