use super::{
    App, CharacterAggregate, ClassLevel, ContentId, Event, KeyCode, KeyEvent, KeyModifiers,
    LevelUpMode, Path, Screen, campaign_engine, initial_game_state, load_campaign,
};
use storyforge_content::LoadedCampaign;

fn level_one_fighter_with_defense(campaign: &LoadedCampaign) -> CharacterAggregate {
    let fighter_id = ContentId::new("srd2024.class.fighter").unwrap();
    let style_category = ContentId::new("srd2024.category.fighting-style").unwrap();
    let defense_option = ContentId::new("srd2024.option.style-defense").unwrap();
    let hit_die = campaign
        .ruleset
        .catalog
        .classes
        .iter()
        .find(|class| class.id == fighter_id)
        .expect("the 2024 Fighter should be defined")
        .hit_die;
    let mut character = CharacterAggregate::new(
        campaign.ruleset.manifest.id.clone(),
        campaign.ruleset.fingerprint.clone(),
    );
    character.classes.push(ClassLevel {
        class_id: fighter_id,
        level: 1,
        hit_die,
    });
    character.experience = campaign
        .ruleset
        .catalog
        .experience
        .threshold_for_level(2)
        .expect("level two should have an XP threshold");
    character
        .selections
        .insert(style_category, vec![defense_option.clone()]);
    let defense = campaign
        .ruleset
        .catalog
        .options
        .iter()
        .find(|option| option.id == defense_option)
        .expect("Defense should be a Fighting Style option");
    storyforge_core::apply_option(&mut character, defense, &campaign.ruleset.catalog)
        .expect("the starting style should apply");
    character
}

#[test]
fn fighter_can_replace_a_style_during_terminal_level_up() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut campaign = load_campaign(&pack).expect("the 2024 Wizard campaign should load");
    let save_dir = super::temporary_save_dir();
    campaign.root = save_dir.clone();

    let defense_option = ContentId::new("srd2024.option.style-defense").unwrap();
    let defense_feature = ContentId::new("srd2024.feature.fighter.defense").unwrap();
    let archery_option = ContentId::new("srd2024.option.style-archery").unwrap();
    let archery_feature = ContentId::new("srd2024.feature.fighter.archery").unwrap();
    let mut state = initial_game_state(&campaign).expect("the campaign should initialize");
    state.character = Some(level_one_fighter_with_defense(&campaign));
    let mut app = App {
        engine: campaign_engine(state, &campaign).expect("the campaign engine should build"),
        campaign: Some(campaign),
        screen: Screen::Story,
        ..App::default()
    };
    app.handle_event(&Event::Key(KeyEvent::new(
        KeyCode::Char('u'),
        KeyModifiers::NONE,
    )));

    let workflow = app
        .level_up
        .as_ref()
        .expect("the Fighter should have a level-two workflow");
    assert_eq!(workflow.next_level, 2);
    assert_eq!(workflow.mode, LevelUpMode::FeatureChoices(0));
    let candidates = app.level_up_feature_choice_candidates();
    assert!(candidates.iter().any(|option| option.id == archery_option));
    assert!(!candidates.iter().any(|option| option.id == defense_option));

    let archery_index = candidates
        .iter()
        .position(|option| option.id == archery_option)
        .expect("Archery should be selectable");
    for _ in 0..archery_index {
        app.handle_event(&Event::Key(KeyEvent::new(
            KeyCode::Down,
            KeyModifiers::NONE,
        )));
    }
    app.handle_event(&Event::Key(KeyEvent::new(
        KeyCode::Enter,
        KeyModifiers::NONE,
    )));
    assert_eq!(
        app.level_up.as_ref().unwrap().selection.new_feature_choices
            [&ContentId::new("srd2024.category.fighting-style").unwrap()],
        vec![archery_option]
    );

    app.handle_event(&Event::Key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)));
    assert_eq!(app.level_up.as_ref().unwrap().mode, LevelUpMode::Review);
    app.handle_event(&Event::Key(KeyEvent::new(
        KeyCode::Enter,
        KeyModifiers::NONE,
    )));
    let character = app
        .engine
        .state()
        .character
        .as_ref()
        .expect("the leveled character should remain active");
    assert_eq!(character.classes[0].level, 2);
    assert!(character.features.contains(&archery_feature));
    assert!(!character.features.contains(&defense_feature));
    assert_eq!(
        character.selections[&ContentId::new("srd2024.category.fighting-style").unwrap()],
        vec![ContentId::new("srd2024.option.style-archery").unwrap()]
    );

    std::fs::remove_dir_all(save_dir).expect("temporary save directory should be removable");
}
