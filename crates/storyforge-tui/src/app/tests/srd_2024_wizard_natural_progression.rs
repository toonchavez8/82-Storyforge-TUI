//! Full catalog acceptance for sequential 2024 Wizard level-up choices.

use std::{collections::BTreeSet, fs, path::Path};

use storyforge_core::ContentId;

use crate::action::UiAction;

use super::super::{App, CampaignLaunchMode, LevelUpMode, load_campaign};

const WIZARD_CLASS: &str = "srd2024.class.wizard";
const FIREBALL: &str = "srd2024.spell.fireball";
const LIGHTNING_BOLT: &str = "srd2024.spell.lightning-bolt";
const MAGE_ARMOR: &str = "srd2024.spell.mage-armor";
const BLUR: &str = "srd2024.spell.blur";

fn select_spell(app: &mut App, spell_id: &str) -> u8 {
    let spell_id = ContentId::new(spell_id).expect("the authored spell ID is valid");
    app.level_up.as_mut().expect("the draft remains open").mode = LevelUpMode::Spells;
    let candidate = app
        .level_up_candidates()
        .iter()
        .find(|spell| spell.id == spell_id)
        .map(|spell| (spell.level, spell.id.clone()))
        .expect("the requested spell is offered by the chooser");
    let index = app
        .level_up_candidates()
        .iter()
        .position(|spell| spell.id == candidate.1)
        .expect("the selected spell remains in the candidate list");
    app.level_up
        .as_mut()
        .expect("the draft remains open")
        .selected = index;
    app.update(UiAction::Confirm);
    candidate.0
}

fn select_cantrip(app: &mut App) -> ContentId {
    app.level_up.as_mut().expect("the draft remains open").mode = LevelUpMode::Cantrips;
    let mut candidates = app
        .level_up_candidates()
        .iter()
        .map(|spell| spell.id.clone())
        .collect::<Vec<_>>();
    candidates.sort();
    let selected = candidates
        .into_iter()
        .find(|id| {
            !app.level_up
                .as_ref()
                .expect("the draft remains open")
                .selection
                .new_cantrips
                .contains(id)
        })
        .expect("an unselected authored cantrip is available");
    let index = app
        .level_up_candidates()
        .iter()
        .position(|spell| spell.id == selected)
        .expect("the selected cantrip remains in the candidate list");
    app.level_up
        .as_mut()
        .expect("the draft remains open")
        .selected = index;
    app.update(UiAction::Confirm);
    selected
}

fn select_feature_choice(app: &mut App, index: usize, preferred: Option<&str>) -> ContentId {
    app.level_up.as_mut().expect("the draft remains open").mode =
        LevelUpMode::FeatureChoices(index);
    let candidates = app.level_up_feature_choice_candidates();
    let selected_id = preferred
        .and_then(|preferred| {
            candidates
                .iter()
                .find(|option| option.id.as_str() == preferred)
                .map(|option| option.id.clone())
        })
        .or_else(|| {
            let mut ids = candidates
                .iter()
                .map(|option| option.id.clone())
                .collect::<Vec<_>>();
            ids.sort();
            ids.into_iter().find(|id| {
                !app.level_up
                    .as_ref()
                    .expect("the draft remains open")
                    .selection
                    .new_feature_choices
                    .values()
                    .any(|selected| selected.contains(id))
            })
        })
        .expect("an eligible feature choice is offered");
    let index_in_candidates = app
        .level_up_feature_choice_candidates()
        .iter()
        .position(|option| option.id == selected_id)
        .expect("the feature choice remains in its candidate list");
    app.level_up
        .as_mut()
        .expect("the draft remains open")
        .selected = index_in_candidates;
    app.update(UiAction::Confirm);
    selected_id
}

fn count_known_spells(app: &App, level: u8) -> usize {
    let campaign = app
        .campaign
        .as_ref()
        .expect("the Wizard campaign is loaded");
    let character = app
        .engine
        .state()
        .character
        .as_ref()
        .expect("the Wizard is active");
    character
        .spellcasting
        .known_spells
        .iter()
        .filter(|id| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .any(|spell| spell.id == **id && spell.level == level)
        })
        .count()
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "the regression follows one real chooser draft per Wizard level through resume"
)]
fn wizard_learns_the_full_spellbook_through_level_twenty_and_resumes_capstones() {
    let (mut app, save_dir) = super::scholar_fixture();
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");

    for next_level in 2..=20 {
        let required_xp = app
            .campaign
            .as_ref()
            .expect("the Wizard campaign is loaded")
            .ruleset
            .catalog
            .experience
            .threshold_for_level(next_level)
            .expect("the ruleset supplies every level threshold");
        let mut state = app.engine.state().clone();
        state
            .character
            .as_mut()
            .expect("the Wizard is active")
            .experience = required_xp;
        app.engine = super::super::campaign_engine(
            state,
            app.campaign
                .as_ref()
                .expect("the Wizard campaign is loaded"),
        )
        .expect("the progression state remains valid");

        app.update(UiAction::OpenLevelUp);
        assert_eq!(app.screen, super::super::Screen::LevelUp);
        assert!(app.level_up_message.is_none(), "{:?}", app.level_up_message);
        let (maximum_spell_level, spell_choices, cantrip_choices) = {
            let workflow = app.level_up.as_ref().expect("the chooser opens");
            assert_eq!(workflow.next_level, next_level);
            (
                workflow.maximum_spell_level,
                workflow.spells_required,
                workflow.cantrips_required,
            )
        };
        assert_eq!(spell_choices, 2, "level {next_level}");
        app.level_up.as_mut().expect("the draft remains open").mode = LevelUpMode::Spells;
        assert!(
            app.level_up_candidates()
                .iter()
                .all(|spell| spell.level <= maximum_spell_level),
            "level {next_level} offered a spell above its slot ceiling"
        );

        let mut learned_this_level = Vec::new();
        for _ in 0..spell_choices {
            let preferred = match (next_level, learned_this_level.len()) {
                (3, 0) => Some(BLUR),
                (5, 0) => Some(FIREBALL),
                (5, 1) => Some(LIGHTNING_BOLT),
                _ => None,
            };
            let spell_id = if let Some(preferred) = preferred {
                let spell = ContentId::new(preferred).expect("the authored spell ID is valid");
                assert!(
                    app.level_up_candidates()
                        .iter()
                        .any(|candidate| candidate.id == spell),
                    "{preferred} is not offered at Wizard level {next_level}"
                );
                spell
            } else {
                let mut candidates = app
                    .level_up_candidates()
                    .iter()
                    .filter(|spell| spell.level > 0)
                    .map(|spell| (spell.level, spell.id.clone()))
                    .collect::<Vec<_>>();
                candidates.sort();
                let selected = app
                    .level_up
                    .as_ref()
                    .expect("the draft remains open")
                    .selection
                    .new_spells
                    .clone();
                candidates
                    .into_iter()
                    .find(|(_, id)| !selected.contains(id))
                    .map(|(_, id)| id)
                    .expect("two distinct authored spells are available for each level")
            };
            let level = select_spell(&mut app, spell_id.as_str());
            assert!(level > 0 && level <= maximum_spell_level);
            learned_this_level.push(spell_id);
        }

        for _ in 0..cantrip_choices {
            select_cantrip(&mut app);
        }

        let feature_choices = app
            .level_up
            .as_ref()
            .expect("the draft remains open")
            .feature_choices
            .clone();
        for (index, grant) in feature_choices.iter().enumerate() {
            for choice in 0..usize::from(grant.minimum) {
                let preferred = match (next_level, grant.category.as_str(), choice) {
                    (18, "srd2024.category.mastery-1", 0) => Some(MAGE_ARMOR),
                    (18, "srd2024.category.mastery-2", 0) => Some(BLUR),
                    (20, "srd2024.category.signature-spells", 0) => Some(FIREBALL),
                    (20, "srd2024.category.signature-spells", 1) => Some(LIGHTNING_BOLT),
                    _ => None,
                };
                select_feature_choice(&mut app, index, preferred);
            }
        }

        app.level_up.as_mut().expect("the draft remains open").mode = LevelUpMode::Review;
        app.update(UiAction::Confirm);
        let character = app
            .engine
            .state()
            .character
            .as_ref()
            .expect("the Wizard remains active");
        assert_eq!(character.classes[0].level, next_level);
        let known = character
            .spellcasting
            .known_spells
            .iter()
            .collect::<BTreeSet<_>>();
        assert_eq!(known.len(), character.spellcasting.known_spells.len());
        let profile = app
            .campaign
            .as_ref()
            .expect("the Wizard campaign is loaded")
            .ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == WIZARD_CLASS)
            .expect("the Wizard progression is defined");
        let row = profile
            .progression_at(next_level)
            .expect("the current Wizard level has a progression row");
        assert_eq!(count_known_spells(&app, 0), usize::from(row.cantrips_known));
        assert_eq!(
            character.spellcasting.known_spells.len() - count_known_spells(&app, 0),
            usize::from(row.spells_known),
            "level {next_level} must match its authored spellbook total"
        );
    }

    let character = app
        .engine
        .state()
        .character
        .as_ref()
        .expect("the level-twenty Wizard is active");
    for (category, spell_id) in [
        ("srd2024.category.mastery-1", MAGE_ARMOR),
        ("srd2024.category.mastery-2", BLUR),
        ("srd2024.category.signature-spells", FIREBALL),
        ("srd2024.category.signature-spells", LIGHTNING_BOLT),
    ] {
        let spell = ContentId::new(spell_id).expect("the authored spell ID is valid");
        let category = ContentId::new(category).expect("the feature category ID is valid");
        assert!(character.selections[&category].contains(&spell));
        assert!(character.spellcasting.prepared_spells.contains(&spell));
    }
    assert_eq!(count_known_spells(&app, 0), 5);
    assert_eq!(character.spellcasting.known_spells.len(), 49);
    let prepared_spells = character.spellcasting.prepared_spells.clone();

    app.persist_save()
        .expect("the level-twenty Wizard is saved");
    let mut resume_campaign = load_campaign(&pack).expect("the Wizard campaign reloads");
    resume_campaign.root.clone_from(&save_dir);
    let resumed = App::load_campaign_mode(resume_campaign, CampaignLaunchMode::Load)
        .expect("the complete Wizard progression resumes");
    let resumed_character = resumed
        .engine
        .state()
        .character
        .as_ref()
        .expect("the resumed Wizard remains active");
    assert_eq!(resumed_character.classes[0].level, 20);
    assert_eq!(resumed_character.spellcasting.known_spells.len(), 49);
    assert_eq!(
        resumed_character.spellcasting.prepared_spells,
        prepared_spells
    );
    for spell_id in [MAGE_ARMOR, BLUR, FIREBALL, LIGHTNING_BOLT] {
        let spell = ContentId::new(spell_id).expect("the authored spell ID is valid");
        assert!(
            resumed_character
                .selections
                .values()
                .any(|selected| selected.contains(&spell))
        );
        assert!(
            resumed_character
                .spellcasting
                .prepared_spells
                .contains(&spell)
        );
    }

    fs::remove_dir_all(save_dir).expect("the temporary campaign is removed");
}
