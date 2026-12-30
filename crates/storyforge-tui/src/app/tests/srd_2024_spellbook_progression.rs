//! Level-thirteen Wizard choices and terminal casts for the progression spells.

use std::{fs, path::Path};

use storyforge_core::{
    CharacterResource, CombatTarget, ContentId, DiceGroup, GameEvent, SpellEffectApplication,
};

use crate::action::UiAction;

use super::super::{
    App, CampaignLaunchMode, LevelUpMode, LoadedCampaign, SaveEnvelope, Screen, campaign_engine,
    load_campaign,
};

fn level_fifteen_fixture_spell(source: &str, replacement: &str) -> (App, std::path::PathBuf) {
    level_fifteen_fixture_spell_with_target_hp(source, replacement, 1_000)
}

pub(super) fn level_fifteen_fixture_spell_with_target_hp(
    source: &str,
    replacement: &str,
    target_hit_points: i32,
) -> (App, std::path::PathBuf) {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let mut app = App::load_new_pack(&pack).expect("the Wizard campaign loads");
    let save_dir = super::temporary_save_dir();
    let mut campaign = app
        .campaign
        .take()
        .expect("the Wizard campaign remains loaded");
    campaign.root.clone_from(&save_dir);

    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/fixtures/srd2024-wizard-sunburst.ron");
    let fixture = fs::read_to_string(fixture_path).expect("the level-fifteen fixture is readable");
    let expected_occurrences = if source == "srd2024.spell.fire-bolt" {
        2
    } else {
        4
    };
    assert_eq!(fixture.matches(source).count(), expected_occurrences);
    let fixture = fixture.replace(source, replacement);
    let envelope: SaveEnvelope = ron::from_str(&fixture).expect("the fixture parses");
    let mut state = envelope.payload.game;
    let level_fifteen = campaign
        .ruleset
        .catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
        .and_then(|profile| profile.progression_at(15))
        .expect("the Wizard has level-fifteen spell slots");
    state
        .character
        .as_mut()
        .expect("the fixture has a character")
        .spellcasting
        .slots = level_fifteen
        .slot_maxima
        .iter()
        .enumerate()
        .filter(|(_, maximum)| **maximum > 0)
        .map(|(index, maximum)| {
            (
                u8::try_from(index + 1).expect("spell slot level fits"),
                CharacterResource {
                    current: i32::from(*maximum),
                    maximum: i32::from(*maximum),
                },
            )
        })
        .collect();
    let spell = ContentId::new(replacement).expect("valid spell ID");
    let combat = state
        .combat
        .as_mut()
        .expect("the fixture has a practice duel");
    combat.setup.enemy_hp = target_hit_points;
    combat.enemy_hp = target_hit_points;
    combat.setup.enemy_ac = 0;
    combat.setup.enemy_attack_bonus = i8::MIN;
    if let Some(opponent) = &mut combat.setup.opponent {
        opponent.distance_feet = if replacement == "srd2024.spell.chill-touch" {
            5
        } else {
            30
        };
    }
    for ability in ["core.ability.constitution", "core.ability.dexterity"] {
        combat
            .setup
            .enemy_saving_throw_modifiers
            .insert(ContentId::new(ability).expect("valid ability ID"), i8::MIN);
    }
    if matches!(
        replacement,
        "srd2024.spell.hideous-laughter"
            | "srd2024.spell.charm-person"
            | "srd2024.spell.charm-monster"
            | "srd2024.spell.phantasmal-killer"
    ) {
        combat.setup.enemy_saving_throw_modifiers.insert(
            ContentId::new("core.ability.wisdom").expect("valid ability ID"),
            i8::MIN,
        );
    }

    app.engine = campaign_engine(state, &campaign).expect("the fixture duel initializes");
    app.campaign = Some(campaign);
    app.screen = Screen::Story;
    assert!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard is active")
            .spellcasting
            .known_spells
            .contains(&spell)
    );
    (app, save_dir)
}

fn matching_damage_applications(
    applications: &[SpellEffectApplication],
    damage_type: &ContentId,
    expected_dice: &[DiceGroup],
) -> usize {
    applications
        .iter()
        .map(|application| match application {
            SpellEffectApplication::Damage {
                damage_type: actual_type,
                roll,
                ..
            } => usize::from(actual_type == damage_type && roll.request.dice == expected_dice),
            SpellEffectApplication::RangedSpellAttack {
                on_hit, on_miss, ..
            } => {
                matching_damage_applications(on_hit, damage_type, expected_dice)
                    + matching_damage_applications(on_miss, damage_type, expected_dice)
            }
            SpellEffectApplication::SavingThrow { effects, .. }
            | SpellEffectApplication::SavingThrowAutomaticallySucceeded { effects, .. } => {
                matching_damage_applications(effects, damage_type, expected_dice)
            }
            SpellEffectApplication::Area { targets, .. } => targets
                .iter()
                .map(|target| {
                    matching_damage_applications(&target.effects, damage_type, expected_dice)
                })
                .sum(),
            _ => 0,
        })
        .sum()
}

fn cast_spell_and_resume(
    source_spell: &str,
    spell_id: &str,
    slot_level: Option<u8>,
    damage_type: &str,
    expected_dice: &[DiceGroup],
    expected_damage_count: usize,
) {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let (mut app, save_dir) = level_fifteen_fixture_spell(source_spell, spell_id);
    let spell = ContentId::new(spell_id).expect("valid spell ID");
    let damage =
        ContentId::new(format!("srd2024.damage.{damage_type}")).expect("valid damage type ID");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("the test spell appears in the Wizard spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, slot_level);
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
        .expect("the cast event is recorded");
    assert_eq!(
        matching_damage_applications(&cast.applications, &damage, expected_dice),
        expected_damage_count,
        "expected {expected_damage_count} {damage_type} damage application(s) with {expected_dice:?}; got {:#?}",
        cast.applications,
    );
    if let Some(level) = slot_level {
        assert_eq!(
            app.engine
                .state()
                .character
                .as_ref()
                .expect("the Wizard remains active")
                .spellcasting
                .slots[&level]
                .current,
            0
        );
    }
    app.persist_save().expect("the resolved cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the spell cast resumes");
    assert!(resumed.engine.state().event_log.iter().any(|event| matches!(
        event,
        GameEvent::TargetedSpellCast(cast)
            if cast.magic_events.iter().any(|event| {
                matches!(event, storyforge_core::MagicEvent::SpellCastResolved { resolution }
                    if resolution.spell == spell)
            })
    )));
    if let Some(level) = slot_level {
        assert_eq!(
            resumed
                .engine
                .state()
                .character
                .as_ref()
                .expect("the resumed Wizard remains active")
                .spellcasting
                .slots[&level]
                .current,
            0
        );
    }

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}

fn prepare_level_twelve_wizard(app: &mut App, campaign: LoadedCampaign) {
    let profile = campaign
        .ruleset
        .catalog
        .magic_profiles
        .iter()
        .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
        .expect("the Wizard profile exists");
    let grant = profile
        .spell_grants
        .iter()
        .find(|grant| grant.source.as_str() == "srd2024.class.wizard")
        .expect("the Wizard spell grant exists");
    let known = grant
        .spells
        .iter()
        .filter_map(|id| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| &spell.id == id)
        })
        .filter(|spell| {
            spell.level == 0
                || (spell.level <= 6
                    && spell.id.as_str() != "srd2024.spell.circle-of-death"
                    && spell.id.as_str() != "srd2024.spell.greater-invisibility"
                    && spell.id.as_str() != "srd2024.spell.blindness-deafness"
                    && spell.id.as_str() != "srd2024.spell.hideous-laughter"
                    && spell.id.as_str() != "srd2024.spell.web"
                    && spell.id.as_str() != "srd2024.spell.disguise-self"
                    && spell.id.as_str() != "srd2024.spell.charm-person"
                    && spell.id.as_str() != "srd2024.spell.charm-monster"
                    && spell.id.as_str() != "srd2024.spell.phantasmal-killer")
        })
        .map(|spell| spell.id.clone())
        .collect::<Vec<_>>();
    let row_twelve = profile
        .progression_at(12)
        .expect("level twelve progression exists");
    let mut state = app.engine.state().clone();
    let character = state.character.as_mut().expect("the Wizard is active");
    character.classes[0].level = 12;
    character.experience = 120_000;
    character.spellcasting.known_spells.clone_from(&known);
    character.spellcasting.prepared_spells = known
        .iter()
        .filter(|id| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| &spell.id == *id)
                .is_some_and(|spell| spell.level > 0)
        })
        .take(16)
        .cloned()
        .collect();
    character.spellcasting.slots = row_twelve
        .slot_maxima
        .iter()
        .enumerate()
        .filter(|(_, maximum)| **maximum > 0)
        .map(|(index, maximum)| {
            (
                u8::try_from(index + 1).expect("spell slot level fits"),
                CharacterResource {
                    current: i32::from(*maximum),
                    maximum: i32::from(*maximum),
                },
            )
        })
        .collect();
    app.engine = campaign_engine(state, &campaign).expect("the level-twelve Wizard initializes");
    app.campaign = Some(campaign);
}

fn choose_level_up_spell(app: &mut App, spell_id: &str) {
    let selection = ContentId::new(spell_id).expect("valid spell ID");
    let index = app
        .level_up_candidates()
        .iter()
        .position(|spell| spell.id == selection)
        .expect("each new spell remains selectable");
    app.level_up.as_mut().expect("the chooser is open").selected = index;
    app.update(UiAction::Confirm);
}

#[test]
fn level_thirteen_chooser_offers_all_choices_for_two_distinct_spells() {
    let (mut app, save_dir) = super::scholar_fixture();
    let campaign = app
        .campaign
        .take()
        .expect("the Wizard campaign remains loaded");
    prepare_level_twelve_wizard(&mut app, campaign);
    app.update(UiAction::OpenLevelUp);
    assert_eq!(app.screen, Screen::LevelUp);
    assert_eq!(
        app.level_up
            .as_ref()
            .unwrap_or_else(|| panic!("the chooser opens: {:?}", app.level_up_message))
            .mode,
        LevelUpMode::Spells
    );

    let mut available = app
        .level_up_candidates()
        .iter()
        .map(|spell| spell.id.as_str().to_owned())
        .collect::<Vec<_>>();
    available.sort_unstable();
    assert_eq!(
        available,
        [
            "srd2024.spell.blindness-deafness".to_owned(),
            "srd2024.spell.charm-monster".to_owned(),
            "srd2024.spell.charm-person".to_owned(),
            "srd2024.spell.circle-of-death".to_owned(),
            "srd2024.spell.disguise-self".to_owned(),
            "srd2024.spell.finger-of-death".to_owned(),
            "srd2024.spell.greater-invisibility".to_owned(),
            "srd2024.spell.hideous-laughter".to_owned(),
            "srd2024.spell.phantasmal-killer".to_owned(),
            "srd2024.spell.web".to_owned()
        ]
    );
    for spell_id in [
        "srd2024.spell.blindness-deafness",
        "srd2024.spell.circle-of-death",
    ] {
        choose_level_up_spell(&mut app, spell_id);
    }
    let mut selected = app
        .level_up
        .as_ref()
        .expect("the level-up draft remains open")
        .selection
        .new_spells
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect::<Vec<_>>();
    selected.sort_unstable();
    assert_eq!(
        selected,
        [
            "srd2024.spell.blindness-deafness".to_owned(),
            "srd2024.spell.circle-of-death".to_owned(),
        ]
    );
    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}

#[test]
fn level_fifteen_wizard_casts_blindness_and_resumes_its_repeating_save_condition() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let (mut app, save_dir) =
        level_fifteen_fixture_spell("srd2024.spell.sunburst", "srd2024.spell.blindness-deafness");
    let spell = ContentId::new("srd2024.spell.blindness-deafness").expect("valid spell ID");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Blindness/Deafness appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(2));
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
        .expect("the resolved cast event is saved");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::SavingThrow {
            success: false,
            effects,
            ..
        }] if matches!(
            effects.as_slice(),
            [SpellEffectApplication::ConditionsChanged {
                target: CombatTarget::Enemy,
                condition,
                current,
                ..
            }] if condition.as_str() == "srd2024.condition.blindness-deafness"
                && current.iter().any(|active| {
                    active.rounds_remaining > 0
                        && active.ends_on_save
                            == Some("core.ability.constitution".parse().expect("ability ID"))
                        && active.save_timing == storyforge_core::ConditionSaveTiming::EndOfTurn
                })
        )
    ));
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&2]
            .current,
        2
    );
    app.persist_save().expect("the resolved cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the resolved Blinded condition resumes");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .expect("the duel remains active")
            .conditions
            .iter()
            .any(|active| {
                active.condition.as_str() == "srd2024.condition.blindness-deafness"
                    && active.rounds_remaining > 0
                    && active.ends_on_save
                        == Some("core.ability.constitution".parse().expect("ability ID"))
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}

#[test]
fn level_fifteen_wizard_casts_hideous_laughter_and_resumes_its_repeating_save_condition() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let (mut app, save_dir) =
        level_fifteen_fixture_spell("srd2024.spell.sunburst", "srd2024.spell.hideous-laughter");
    let spell = ContentId::new("srd2024.spell.hideous-laughter").expect("valid spell ID");

    app.update(UiAction::OpenSpellbook);
    app.spellbook_selected = app
        .spellbook_entries()
        .iter()
        .position(|entry| entry.id == spell)
        .expect("Hideous Laughter appears in the prepared spellbook");
    app.update(UiAction::CastSpell);
    assert!(app.spellbook_casting(), "{:?}", app.creation_message);
    assert_eq!(app.spellbook_cast_slot, Some(1));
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
        .expect("the resolved cast event is saved");
    assert!(matches!(
        cast.applications.as_slice(),
        [SpellEffectApplication::SavingThrow {
            success: false,
            effects,
            ..
        }] if matches!(
            effects.as_slice(),
            [SpellEffectApplication::ConditionsChanged {
                target: CombatTarget::Enemy,
                condition,
                current,
                ..
            }] if condition.as_str() == "srd2024.condition.hideous-laughter"
                && current.iter().any(|active| {
                    active.rounds_remaining == 10
                        && active.ends_on_save
                            == Some("core.ability.wisdom".parse().expect("ability ID"))
                        && active.save_timing == storyforge_core::ConditionSaveTiming::EndOfTurn
                })
        )
    ));
    assert_eq!(
        app.engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active")
            .spellcasting
            .slots[&1]
            .current,
        3
    );
    app.persist_save().expect("the resolved cast is saved");

    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the resolved Hideous Laughter cast resumes");
    assert!(
        resumed
            .engine
            .state()
            .combat
            .as_ref()
            .expect("the duel remains active")
            .conditions
            .iter()
            .any(|active| {
                active.target == CombatTarget::Enemy
                    && active.condition.as_str() == "srd2024.condition.hideous-laughter"
                    && active.rounds_remaining == 10
                    && active.ends_on_save
                        == Some("core.ability.wisdom".parse().expect("ability ID"))
            })
    );

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}

#[test]
fn level_fifteen_wizard_casts_circle_of_death_and_saves_its_area_damage() {
    cast_spell_and_resume(
        "srd2024.spell.sunburst",
        "srd2024.spell.circle-of-death",
        Some(6),
        "necrotic",
        &[DiceGroup { count: 8, sides: 8 }],
        2,
    );
}

#[test]
fn level_fifteen_wizard_casts_sunbeam_and_saves_its_failed_save_damage() {
    cast_spell_and_resume(
        "srd2024.spell.sunburst",
        "srd2024.spell.sunbeam",
        Some(6),
        "radiant",
        &[DiceGroup { count: 6, sides: 8 }],
        1,
    );
}

#[test]
fn level_fifteen_wizard_casts_chill_touch_and_saves_its_scaled_damage() {
    cast_spell_and_resume(
        "srd2024.spell.fire-bolt",
        "srd2024.spell.chill-touch",
        None,
        "necrotic",
        &[DiceGroup {
            count: 1,
            sides: 10,
        }],
        3,
    );
}

#[test]
fn level_fifteen_wizard_casts_disintegrate_and_saves_its_failed_save_damage() {
    cast_spell_and_resume(
        "srd2024.spell.sunburst",
        "srd2024.spell.disintegrate",
        Some(6),
        "force",
        &[
            DiceGroup {
                count: 10,
                sides: 6,
            },
            DiceGroup {
                count: 40,
                sides: 1,
            },
        ],
        1,
    );
}

#[test]
fn level_fifteen_wizard_casts_finger_of_death_and_saves_its_half_damage_save() {
    cast_spell_and_resume(
        "srd2024.spell.sunburst",
        "srd2024.spell.finger-of-death",
        Some(7),
        "necrotic",
        &[
            DiceGroup { count: 7, sides: 8 },
            DiceGroup {
                count: 30,
                sides: 1,
            },
        ],
        1,
    );
}
