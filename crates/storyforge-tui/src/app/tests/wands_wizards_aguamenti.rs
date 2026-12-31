//! Spellbook casting, save/resume, and isolated playtest setup for Aguamenti.

use std::path::{Path, PathBuf};

use storyforge_core::{
    CombatAreaKind, CombatCondition, CombatState, CombatTarget, ConditionSaveTiming, ContentId,
    GameEvent, SpellEffectApplication,
};

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, Screen, campaign_engine};

const AGUAMENTI: &str = "ww.spell.aguamenti";
const INCENDIO: &str = "ww.spell.incendio-glacia";
const FLAME_CONDITION: &str = "ww.condition.incendio-glacia";

#[test]
fn aguamenti_casts_from_spellbook_and_resumes_its_dousing_cone() {
    let (mut app, save_dir) = super::level_up_fixture(5);
    configure_aguamenti_duel(&mut app);

    let spell = ContentId::new(AGUAMENTI).expect("valid spell ID");
    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Aguamenti appears in the spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_target, CombatTarget::Player);
    assert!(
        app.spellbook_cast_preview_text()
            .expect("the staged spell has preview text")
            .contains("forward water cone 30 ft from the caster")
    );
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
        .expect("the spell cast is recorded");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::CombatAreaCreated {
            area,
            dispelled_conditions,
        }] if area.kind == CombatAreaKind::FlameDousingCone
            && area.center_feet_from_player == 0
            && area.radius_feet == 30
            && dispelled_conditions.len() == 2
    ));

    app.persist_save().expect("the duel save is written");
    let campaign = app.campaign.take().expect("campaign remains loaded");
    let resumed = App::load_campaign_mode(campaign, CampaignLaunchMode::Load)
        .expect("the saved Aguamenti duel resumes");
    let combat = resumed
        .engine
        .state()
        .combat
        .as_ref()
        .expect("the duel resumes");
    assert!(combat.conditions.is_empty());
    assert!(combat.areas.iter().any(|area| {
        area.source_spell == spell
            && area.kind == CombatAreaKind::FlameDousingCone
            && area.rounds_remaining == 9
    }));

    std::fs::remove_dir_all(save_dir).expect("the temporary test save is removed");
}

#[test]
#[ignore = "creates a disposable Academy copy for the interactive Aguamenti playtest"]
fn prepare_aguamenti_terminal_fixture() {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination = std::env::var_os("STORYFORGE_AGUAMENTI_PLAYTEST_DESTINATION")
        .map(PathBuf::from)
        .map_or_else(
            || project_root.join("target/wands-wizards-aguamenti-playtest"),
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
        "choose another destination because this playtest copy already exists"
    );
    copy_directory_without_saves(&source_pack, &destination)
        .expect("the isolated Academy playtest copy is created");

    let (mut app, temporary_save_dir) = super::level_up_fixture(5);
    app.campaign
        .as_mut()
        .expect("the Academy campaign is loaded")
        .root = destination.clone();
    configure_aguamenti_duel(&mut app);
    app.persist_save()
        .expect("the prepared duel is saved into the isolated copy");
    std::fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary fixture directory is removed");

    println!(
        "Prepared the Aguamenti playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
}

fn configure_aguamenti_duel(app: &mut App) {
    let campaign = app.campaign.take().expect("the Academy campaign is loaded");
    let spell = ContentId::new(AGUAMENTI).expect("valid spell ID");
    let flame_spell = ContentId::new(INCENDIO).expect("valid source spell ID");
    let flame_condition = ContentId::new(FLAME_CONDITION).expect("valid condition ID");
    let mut state = app.engine.state().clone();
    let character = state
        .character
        .as_mut()
        .expect("the W&W character is present");
    character.spellcasting.known_spells.push(spell.clone());

    let mut setup = campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .find(|choice| choice.id == "practice-ring")
        .and_then(|choice| choice.combat.clone())
        .expect("the Academy defines a practice duel");
    setup.enemy_hp = 1_000;
    setup.enemy_attack_bonus = i8::MIN;
    setup.victory_target = None;
    setup
        .opponent
        .as_mut()
        .expect("the practice opponent is modeled")
        .distance_feet = 25;

    let mut combat = CombatState::from_setup(setup);
    for target in [CombatTarget::Player, CombatTarget::Enemy] {
        combat.conditions.push(CombatCondition {
            appearance_description: None,
            target,
            condition: flame_condition.clone(),
            source_spell: Some(flame_spell.clone()),
            source_spell_level: Some(0),
            concentration_slot_level: None,
            rounds_remaining: 40,
            ends_on_save: None,
            save_timing: ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
    }
    state.combat = Some(combat);
    let mut player = crate::headless_character(5);
    player.spellcasting.known_cantrips.push(spell.clone());
    player.spellcasting.known_spells.push(spell);
    state.player_character = Some(player);
    app.engine = campaign_engine(state, &campaign).expect("the practice duel initializes");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;
}

fn academy_pack_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo")
}

/// Copies authored campaign files without carrying local save data into the fixture.
fn copy_directory_without_saves(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        let destination_path = destination.join(&name);
        if entry.file_type()?.is_dir() {
            copy_directory_without_saves(&entry.path(), &destination_path)?;
        } else if name != ".storyforge-save.ron" && name != ".storyforge-save.ron.bak" {
            std::fs::copy(entry.path(), destination_path)?;
        }
    }
    Ok(())
}
