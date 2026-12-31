//! Reconcile saved character-creation drafts with newer authored choice steps.
//!
//! Completed characters are left alone; the migration only advances configured
//! drafts when an exact predecessor release established the old step layout.

use super::super::{ContentId, CreationStage, RulesetCatalog, SavePayload};
use super::backfills::backfill_srd_slot_recovery;
use super::published::is_recent_academy_ruleset;

pub(in crate::app) fn migrate_srd_character_and_creation(
    payload: &mut SavePayload,
    catalog: &RulesetCatalog,
    previous_version: &str,
) {
    backfill_srd_slot_recovery(&mut payload.game, catalog);
    if payload.game.character.is_some()
        || payload.game.player_character.is_some()
        || payload.creation.stage != CreationStage::Configured
    {
        return;
    }
    let Some(first_new_step) = catalog
        .creation_steps
        .iter()
        .position(|step| step.id.as_str() == "srd2014.step.fighter-style")
    else {
        return;
    };
    let Some(armor_step) = catalog
        .creation_steps
        .iter()
        .position(|step| step.id.as_str() == "srd2014.step.fighter-armor")
    else {
        return;
    };
    if previous_version == "0.1.36" {
        // Earlier Fighter drafts received Chain Mail and an Explorer's Pack.
        if payload.creation.configured_step >= armor_step {
            let selections = &mut payload.creation.draft.selections;
            let fighter = selections
                .get(&ContentId::new("srd2014.category.class").expect("valid content ID"))
                .is_some_and(|options| {
                    options
                        .iter()
                        .any(|id| id.as_str() == "srd2014.class.fighter")
                });
            if fighter {
                for (category, option) in [
                    (
                        "srd2014.category.fighter-armor",
                        "srd2014.option.fighter-chain-mail",
                    ),
                    (
                        "srd2014.category.fighter-pack",
                        "srd2014.option.fighter-explorers-pack",
                    ),
                ] {
                    selections
                        .entry(ContentId::new(category).expect("valid content ID"))
                        .or_insert_with(|| vec![ContentId::new(option).expect("valid content ID")]);
                }
            }
            // Fighter drafts stop at the new thrown-weapon choice. Other
            // classes skip that choice with the two migrated equipment steps.
            payload.creation.configured_step = payload
                .creation
                .configured_step
                .saturating_add(if fighter { 2 } else { 3 });
        }
    } else if payload.creation.configured_step >= first_new_step {
        // Older Wizard drafts skip all five newer Fighter-only screens.
        payload.creation.configured_step = payload.creation.configured_step.saturating_add(5);
    }
}

pub(in crate::app) fn needs_potioneer_creation_migration(
    academy_upgrade: bool,
    previous: &str,
    current: &str,
) -> bool {
    academy_upgrade
        && (current == "1.4-storyforge.154"
            || (is_recent_academy_ruleset(current) && !is_recent_academy_ruleset(previous)))
}

pub(in crate::app) fn migrate_configured_feat_steps(
    payload: &mut SavePayload,
    catalog: &RulesetCatalog,
    previous: &str,
    current: &str,
) {
    let release_number = |version: &str| {
        version
            .strip_prefix("1.4-storyforge.")
            .and_then(|number| number.parse::<u16>().ok())
    };
    let (Some(previous), Some(current)) = (release_number(previous), release_number(current))
    else {
        return;
    };
    if previous < 180 && current >= 180 {
        migrate_skilled_creation_step(payload, catalog);
    }
    if previous < 187 && current >= 187 {
        migrate_linguist_creation_step(payload, catalog);
    }
}

pub(in crate::app) fn migrate_skilled_creation_step(
    payload: &mut SavePayload,
    catalog: &RulesetCatalog,
) {
    if payload.game.character.is_some()
        || payload.game.player_character.is_some()
        || payload.creation.stage != CreationStage::Configured
    {
        return;
    }
    let Some(inserted_step) = catalog
        .creation_steps
        .iter()
        .position(|step| step.id.as_str() == "ww.step.skilled")
    else {
        return;
    };
    // The old flow had no Skilled screen. Preserve the active screen after it.
    if payload.creation.configured_step >= inserted_step {
        payload.creation.configured_step = payload.creation.configured_step.saturating_add(1);
    }
}

pub(in crate::app) fn migrate_linguist_creation_step(
    payload: &mut SavePayload,
    catalog: &RulesetCatalog,
) {
    if payload.game.character.is_some()
        || payload.game.player_character.is_some()
        || payload.creation.stage != CreationStage::Configured
    {
        return;
    }
    let Some(inserted_step) = catalog
        .creation_steps
        .iter()
        .position(|step| step.id.as_str() == "ww.step.linguist")
    else {
        return;
    };
    if payload.creation.configured_step >= inserted_step {
        payload.creation.configured_step = payload.creation.configured_step.saturating_add(1);
    }
}

pub(in crate::app) fn migrate_potioneer_creation_step(
    payload: &mut SavePayload,
    catalog: &RulesetCatalog,
) {
    if payload.game.character.is_some()
        || payload.game.player_character.is_some()
        || payload.creation.stage != CreationStage::Configured
    {
        return;
    }
    let Some(first_new_step) = catalog
        .creation_steps
        .iter()
        .position(|step| step.id.as_str() == "ww.step.common-potion-recipe")
    else {
        return;
    };
    if payload.creation.configured_step < first_new_step {
        return;
    }
    let is_potioneer = payload
        .creation
        .draft
        .selections
        .values()
        .flatten()
        .any(|option| option.as_str() == "ww.background.potioneer");
    // The two new screens precede the old next step. A Potioneer must choose
    // recipes before continuing, while other drafts keep their current screen.
    payload.creation.configured_step = if is_potioneer {
        first_new_step
    } else {
        payload.creation.configured_step.saturating_add(2)
    };
}
