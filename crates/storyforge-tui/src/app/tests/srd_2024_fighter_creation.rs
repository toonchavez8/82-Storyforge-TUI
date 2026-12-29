use std::path::Path;

use super::App;

fn choose(app: &mut App, option_id: &str) {
    let index = app
        .creation_options()
        .iter()
        .position(|option| option.id.as_str() == option_id)
        .unwrap_or_else(|| panic!("{option_id} should be available in this creation step"));
    assert!(
        app.transcript_select(index),
        "{option_id} should be accepted"
    );
}

fn active_step_id(app: &App) -> &str {
    app.campaign
        .as_ref()
        .unwrap()
        .ruleset
        .catalog
        .creation_steps
        .get(app.creation.configured_step)
        .unwrap()
        .id
        .as_str()
}

#[test]
fn terminal_creation_advances_after_three_fighter_masteries() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-fighter");
    let mut app = App::load_pack(&pack).expect("the isolated Fighter campaign should load");
    assert_eq!(active_step_id(&app), "srd2024.step.species");

    choose(&mut app, "srd2024.option.human-medium");
    choose(&mut app, "srd2024.option.criminal");
    choose(&mut app, "srd2024.class.fighter");
    assert_eq!(active_step_id(&app), "srd2024.step.fighter-skills");

    choose(&mut app, "srd2024.option.fighter-skill-athletics");
    choose(&mut app, "srd2024.option.fighter-skill-perception");
    assert_eq!(active_step_id(&app), "srd2024.step.fighter-style");
    choose(&mut app, "srd2024.option.style-defense");
    assert_eq!(active_step_id(&app), "srd2024.step.fighter-mastery");

    choose(&mut app, "srd2024.option.mastery-greatsword");
    choose(&mut app, "srd2024.option.mastery-flail");
    choose(&mut app, "srd2024.option.mastery-javelin");
    assert_eq!(active_step_id(&app), "srd2024.step.fighter-equipment");
    choose(&mut app, "srd2024.option.fighter-equipment-a");

    let masteries = &app.creation.draft.selections
        [&storyforge_core::ContentId::new("srd2024.category.weapon-mastery").unwrap()];
    assert_eq!(masteries.len(), 3);
    for expected in [
        "srd2024.option.mastery-greatsword",
        "srd2024.option.mastery-flail",
        "srd2024.option.mastery-javelin",
    ] {
        assert!(masteries.iter().any(|id| id.as_str() == expected));
    }
}
