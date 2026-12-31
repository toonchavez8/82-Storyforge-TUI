//! Isolated terminal fixture for W&W blindness and visible-target rules.

use std::fs;
use std::path::{Path, PathBuf};

use storyforge_core::{
    CharacterResource, CombatCondition, CombatState, CombatTarget, ConditionSaveTiming, ContentId,
    DiceGroup, SpellSlotState,
};

use super::{campaign_engine, level_up_fixture};

#[test]
#[ignore = "creates a prepared Academy copy for an interactive terminal playtest"]
fn prepare_wands_wizards_visible_spell_terminal_fixture() {
    let source_pack = academy_pack_path();
    let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let destination = std::env::var_os("STORYFORGE_VISIBLE_SPELL_PLAYTEST_DESTINATION")
        .map(PathBuf::from)
        .map_or_else(
            || project_root.join("target/wands-wizards-visible-spell-playtest"),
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

    let (mut app, temporary_save_dir) = level_up_fixture(5);
    let mut campaign = app
        .campaign
        .take()
        .expect("the Academy campaign should be loaded");
    campaign.root.clone_from(&destination);

    let conjunctivia = ContentId::new("ww.spell.conjunctivia").expect("valid spell ID");
    let melofors = ContentId::new("ww.spell.melofors").expect("valid spell ID");
    let obscuro = ContentId::new("ww.condition.obscuro").expect("valid condition ID");
    let mut state = app.engine.state().clone();
    let character = state
        .character
        .as_mut()
        .expect("the fixture should have a character");
    character.spellcasting.known_spells = vec![conjunctivia.clone(), melofors.clone()];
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
    setup.enemy_hp = 100;
    setup.enemy_attack_bonus = -5;
    setup.enemy_damage.dice = vec![DiceGroup { count: 1, sides: 1 }];
    setup.enemy_damage.modifier = 0;
    setup.victory_target = None;

    let mut combat = CombatState::from_setup(setup);
    combat.conditions.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::Player,
        condition: obscuro,
        source_spell: Some(ContentId::new("ww.spell.obscuro").expect("valid spell ID")),
        source_spell_level: Some(1),
        concentration_slot_level: None,
        rounds_remaining: u16::MAX,
        ends_on_save: None,
        save_timing: ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    state.combat = Some(combat);
    state.player_character = Some(crate::headless_character(5));
    let player = state
        .player_character
        .as_mut()
        .expect("the fixture should have player-facing character data");
    player.spellcasting.known_spells = vec![conjunctivia, melofors];
    player.spellcasting.slots[2] = SpellSlotState {
        remaining: 1,
        maximum: 1,
    };

    app.engine = campaign_engine(state, &campaign).expect("the fixture campaign should build");
    app.campaign = Some(campaign);
    app.persist_save()
        .expect("the prepared encounter should be saved into its isolated copy");
    fs::remove_dir_all(temporary_save_dir)
        .expect("the temporary test save should be removed after exporting the copy");

    println!(
        "Prepared the W&W visibility playtest at {}",
        destination.display()
    );
    println!(
        "Launch with: cargo run -p storyforge-tui -- play --pack {}",
        destination.display()
    );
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
