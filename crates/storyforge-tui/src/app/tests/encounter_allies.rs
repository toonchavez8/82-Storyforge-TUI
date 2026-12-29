//! Terminal coverage for encounter-local ally snapshots.

use storyforge_core::{AllyId, BattlefieldDefinition, CombatState, DuelAllyDefinition};

use super::{Focus, Screen, campaign_engine, level_up_fixture_for_class};

#[test]
fn encounter_ally_snapshot_is_visible_in_the_terminal_combat_panel() {
    let (mut app, _save_dir) = level_up_fixture_for_class(1, "ww.casting.willpower", None);
    let campaign = app.campaign.take().expect("campaign should be loaded");
    let mut state = app.engine.state().clone();
    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find_map(|choice| choice.combat.clone())
        .expect("the campaign should define a duel");
    let ally = DuelAllyDefinition {
        id: AllyId(3),
        name: "Courtyard partner".to_owned(),
        hit_points: 8,
        armor_class: 12,
        position_feet: 5,
    };
    setup.battlefield = Some(BattlefieldDefinition {
        allies: vec![ally],
        enemy_attack_target: Some(AllyId(3)),
        ..BattlefieldDefinition::default()
    });
    setup.enemy_attack_bonus = 100;
    state.combat = Some(CombatState::from_setup(setup));
    state.combat.as_mut().unwrap().bonus_action_used = true;
    state.player_character = Some(crate::headless_character(20));
    app.engine = campaign_engine(state, &campaign).expect("fixture campaign should build");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;
    app.focus = Focus::Actions;
    let attack_events = app
        .engine
        .dispatch(storyforge_core::GameCommand::CombatAction {
            action: storyforge_core::CombatAction::EndTurn,
        });
    assert!(attack_events.iter().any(|event| matches!(
        event,
        storyforge_core::GameEvent::CombatAttackResolved {
            target: Some(storyforge_core::CombatTarget::Ally(AllyId(3))),
            hit: true,
            ..
        }
    )));
    let partner_hp = app
        .engine
        .state()
        .combatant_snapshots()
        .into_iter()
        .find_map(|snapshot| {
            (snapshot.actor == storyforge_core::BattlefieldActor::Ally(AllyId(3)))
                .then_some(snapshot.hit_points)
                .flatten()
        })
        .expect("the attacked partner should remain in the combat panel");
    assert!(partner_hp < 8);
    assert!(
        app.engine
            .state()
            .combatant_snapshots()
            .iter()
            .any(|snapshot| {
                snapshot.hit_points == Some(partner_hp) && snapshot.position_feet == Some(5)
            })
    );

    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 36))
        .expect("test terminal should be available");
    terminal
        .draw(|frame| crate::ui::render(frame, &app))
        .expect("combat panel should render");
    let buffer = terminal.backend().buffer();
    let rendered = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|column| buffer[(column, row)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");

    assert!(rendered.contains("Courtyard partner"));
    assert!(rendered.contains(&format!("{partner_hp} HP")));
    assert!(rendered.contains("5 ft"));
}
