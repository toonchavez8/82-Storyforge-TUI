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
        ..BattlefieldDefinition::default()
    });
    state.combat = Some(CombatState::from_setup(setup));
    state.player_character = Some(crate::headless_character(20));
    app.engine = campaign_engine(state, &campaign).expect("fixture campaign should build");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;
    app.focus = Focus::Actions;
    assert!(
        app.engine
            .state()
            .combatant_snapshots()
            .iter()
            .any(|snapshot| {
                snapshot.hit_points == Some(8) && snapshot.position_feet == Some(5)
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
    assert!(rendered.contains("8 HP"));
    assert!(rendered.contains("5 ft"));
}
