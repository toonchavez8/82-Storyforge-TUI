//! Backfills character and world state introduced after a save was written.

use super::{
    AtomicEffect, CharacterResource, ContentId, CreationStage, GameEvent, GameState,
    ProficiencyDomain, RulesetCatalog, SRD_2014_WIZARD_CAMPAIGN, SRD_2024_FIGHTER_CAMPAIGN,
    SRD_2024_WIZARD_CAMPAIGN, SaveCompatibility, SaveEnvelope, SavePayload, apply_option,
    eligible_bonus_spells, is_compatible_academy_release, is_compatible_embedded_ruleset,
    is_compatible_observatory_release, is_compatible_social_release,
    is_compatible_srd_2024_wizard_campaign_release, is_compatible_tactical_release,
    is_compatible_wands_wizards_patch, update_save_ruleset_origin,
};

pub(super) fn backfill_signature_spell_resources(game: &mut GameState) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let Ok(category) = ContentId::new("ww.category.signature_spells") else {
        return false;
    };
    let selected = character
        .selections
        .get(&category)
        .cloned()
        .unwrap_or_default();
    let mut changed = false;
    for spell in selected {
        let Some(slug) = spell.as_str().strip_prefix("ww.spell.") else {
            continue;
        };
        let Ok(resource) = ContentId::new(format!("ww.resource.signature-spell-{slug}")) else {
            continue;
        };
        if let std::collections::btree_map::Entry::Vacant(entry) =
            character.resources.entry(resource)
        {
            entry.insert(CharacterResource {
                current: 1,
                maximum: 1,
            });
            changed = true;
        }
    }
    changed
}

pub(super) fn backfill_academy_rain_wraith_setup(game: &mut GameState) -> bool {
    let Some(combat) = game
        .combat
        .as_mut()
        .filter(|combat| combat.setup.encounter_id.as_str() == "academy.encounter.rain-wraith")
    else {
        return false;
    };
    let (Ok(dexterity), Ok(strength)) = (
        ContentId::new("core.ability.dexterity"),
        ContentId::new("core.ability.strength"),
    ) else {
        return false;
    };
    let mut changed = false;
    if let Some(opponent) = combat.setup.opponent.as_mut() {
        if opponent.size.is_none() {
            opponent.size = Some(storyforge_core::CreatureSize::Medium);
            changed = true;
        }
        if opponent.on_ground.is_none() {
            opponent.on_ground = Some(true);
            changed = true;
        }
    }
    if combat.setup.opponent.is_some() && combat.setup.movement.is_none() {
        combat.setup.movement = Some(storyforge_core::DuelMovement {
            environment: storyforge_core::DuelMovementEnvironment::Ground,
            retreat_limit_feet: 120,
            enemy_speed_feet: 30,
            enemy_attack_range_feet: 30,
            player_basic_range_feet: 60,
        });
        changed = true;
    }
    let modifiers = &mut combat.setup.enemy_saving_throw_modifiers;
    if let std::collections::btree_map::Entry::Vacant(entry) = modifiers.entry(dexterity) {
        entry.insert(2);
        changed = true;
    }
    if let std::collections::btree_map::Entry::Vacant(entry) = modifiers.entry(strength.clone()) {
        entry.insert(1);
        changed = true;
    }
    if let std::collections::btree_map::Entry::Vacant(entry) =
        combat.setup.enemy_ability_check_modifiers.entry(strength)
    {
        entry.insert(1);
        changed = true;
    }
    changed
}

pub(super) fn backfill_social_companion_slots(game: &mut GameState) {
    if let Ok(actor) = ContentId::new("lantern.actor.keeper")
        && let Some(companion) = game.companions.records.get_mut(&actor)
    {
        companion
            .spellcasting
            .slots
            .entry(1)
            .or_insert(storyforge_core::CharacterResource {
                current: 2,
                maximum: 2,
            });
    }
}

pub(super) fn is_recent_academy_ruleset(version: &str) -> bool {
    version
        .strip_prefix("1.4-storyforge.")
        .is_some_and(|suffix| {
            suffix.len() == 3
                && suffix
                    .parse::<u16>()
                    .is_ok_and(|number| (154..=245).contains(&number))
        })
}

pub(super) fn migrate_published_save_if_needed(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    let tactical_upgrade = is_compatible_tactical_release(envelope, compatibility);
    let social_upgrade = is_compatible_social_release(envelope, compatibility);
    let embedded_ruleset_upgrade = is_compatible_embedded_ruleset(envelope, compatibility);
    let observatory_upgrade = is_compatible_observatory_release(envelope, compatibility);
    let wizard_campaign_upgrade =
        is_compatible_srd_2024_wizard_campaign_release(envelope, compatibility);
    let SaveCompatibility {
        campaign_id,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        content_fingerprint,
        previous_srd_fingerprints,
        ruleset_catalog,
    } = compatibility;
    let previous_ruleset_version = &envelope.ruleset_version;
    let academy_upgrade = campaign_id == "academy-demo"
        && ruleset_id == "storyforge.wands-wizards"
        && is_compatible_academy_release(envelope, previous_ruleset_version, ruleset_version);
    let wands_upgrade = academy_upgrade
        || ((campaign_id != "academy-demo" || !is_recent_academy_ruleset(ruleset_version))
            && is_compatible_wands_wizards_patch(
                campaign_id,
                ruleset_id,
                previous_ruleset_version,
                ruleset_version,
            ));
    let srd_upgrade = previous_srd_fingerprints.is_some_and(|predecessors| {
        predecessors.iter().any(|previous| {
            previous_ruleset_version == previous.ruleset_version
                && envelope.ruleset_fingerprint == previous.ruleset_fingerprint
                && envelope.content_fingerprint == previous.campaign_fingerprint
        })
    });
    if !wands_upgrade
        && !srd_upgrade
        && !tactical_upgrade
        && !social_upgrade
        && !embedded_ruleset_upgrade
        && !observatory_upgrade
        && !wizard_campaign_upgrade
    {
        return false;
    }
    if social_upgrade {
        backfill_social_companion_slots(&mut envelope.payload.game);
    }
    if wands_upgrade {
        if needs_potioneer_creation_migration(
            academy_upgrade,
            previous_ruleset_version,
            ruleset_version,
        ) && let Some(catalog) = ruleset_catalog
        {
            migrate_potioneer_creation_step(&mut envelope.payload, catalog);
        }
        if academy_upgrade && let Some(catalog) = ruleset_catalog {
            migrate_configured_feat_steps(
                &mut envelope.payload,
                catalog,
                previous_ruleset_version,
                ruleset_version,
            );
        }
        backfill_signature_spell_resources(&mut envelope.payload.game);
        if let Some(catalog) = ruleset_catalog {
            backfill_school_bonus_spells(&mut envelope.payload.game, catalog);
            backfill_class_feature_grants(&mut envelope.payload.game, catalog);
            backfill_feature_recipe_grants(&mut envelope.payload.game, catalog);
            backfill_potioneer_background_grants(&mut envelope.payload.game, catalog);
            backfill_tough_feat(&mut envelope.payload.game, catalog);
            backfill_sensing_danger_initiative(&mut envelope.payload.game, catalog);
        }
    }
    if srd_upgrade && let Some(catalog) = ruleset_catalog {
        migrate_srd_character_and_creation(
            &mut envelope.payload,
            catalog,
            previous_ruleset_version,
        );
    }
    update_published_campaign_versions(
        envelope,
        compatibility,
        srd_upgrade || wizard_campaign_upgrade,
        observatory_upgrade,
        tactical_upgrade,
    );
    if academy_upgrade {
        "0.1.229".clone_into(&mut envelope.campaign_version);
        migrate_academy_game(&mut envelope.payload.game, ruleset_version);
    }
    update_save_ruleset_origin(
        envelope,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        content_fingerprint,
    );
    true
}

/// Apply campaign version updates after each release's exact migration gate matched.
fn update_published_campaign_versions(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
    srd_upgrade: bool,
    observatory_upgrade: bool,
    tactical_upgrade: bool,
) {
    update_srd_campaign_version(envelope, compatibility, srd_upgrade);
    if observatory_upgrade {
        "0.1.4".clone_into(&mut envelope.campaign_version);
    }
    update_tactical_campaign_version(envelope, tactical_upgrade);
}

/// Update the Wizard campaign version only after an exact published migration gate matched.
fn update_srd_campaign_version(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
    exact_migration_accepted: bool,
) {
    let SaveCompatibility {
        campaign_id,
        content_fingerprint,
        ..
    } = compatibility;
    if exact_migration_accepted
        && campaign_id == "srd-2014-wizard"
        && content_fingerprint == SRD_2014_WIZARD_CAMPAIGN
        && matches!(
            envelope.campaign_version.as_str(),
            "0.1.0" | "0.1.1" | "0.1.2"
        )
    {
        "0.1.3".clone_into(&mut envelope.campaign_version);
        return;
    }
    if exact_migration_accepted
        && campaign_id == "srd-2024-wizard"
        && content_fingerprint == SRD_2024_WIZARD_CAMPAIGN
        && (envelope.campaign_version.is_empty()
            || matches!(
                envelope.campaign_version.as_str(),
                "0.1.0"
                    | "0.1.1"
                    | "0.1.2"
                    | "0.1.3"
                    | "0.1.4"
                    | "0.1.5"
                    | "0.1.6"
                    | "0.1.7"
                    | "0.1.8"
                    | "0.1.9"
                    | "0.1.10"
                    | "0.1.11"
                    | "0.1.12"
                    | "0.1.13"
                    | "0.1.14"
                    | "0.1.15"
                    | "0.1.16"
                    | "0.1.17"
                    | "0.1.18"
                    | "0.1.19"
                    | "0.1.20"
                    | "0.1.21"
                    | "0.1.22"
                    | "0.1.23"
                    | "0.1.24"
                    | "0.1.25"
                    | "0.1.26"
                    | "0.1.27"
                    | "0.1.28"
                    | "0.1.29"
                    | "0.1.30"
                    | "0.1.31"
                    | "0.1.32"
                    | "0.1.33"
                    | "0.1.34"
            ))
    {
        "0.1.35".clone_into(&mut envelope.campaign_version);
        return;
    }
    if exact_migration_accepted
        && campaign_id == "srd-2024-fighter"
        && content_fingerprint == SRD_2024_FIGHTER_CAMPAIGN
        && envelope.campaign_version == "0.1.0"
    {
        "0.1.1".clone_into(&mut envelope.campaign_version);
    }
}

/// Advance tactical-demo saves only after their exact published fingerprint matched.
fn update_tactical_campaign_version(envelope: &mut SaveEnvelope, exact_migration_accepted: bool) {
    if exact_migration_accepted {
        "0.1.8".clone_into(&mut envelope.campaign_version);
    }
}

pub(super) fn migrate_srd_character_and_creation(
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

pub(super) fn migrate_academy_game(game: &mut GameState, ruleset_version: &str) {
    backfill_academy_rain_wraith_setup(game);
    backfill_academy_gate_rumor(game);
    if matches!(
        ruleset_version,
        "1.4-storyforge.160"
            | "1.4-storyforge.161"
            | "1.4-storyforge.162"
            | "1.4-storyforge.163"
            | "1.4-storyforge.164"
            | "1.4-storyforge.165"
            | "1.4-storyforge.166"
            | "1.4-storyforge.167"
            | "1.4-storyforge.168"
            | "1.4-storyforge.169"
            | "1.4-storyforge.170"
            | "1.4-storyforge.171"
            | "1.4-storyforge.172"
            | "1.4-storyforge.173"
            | "1.4-storyforge.174"
            | "1.4-storyforge.175"
            | "1.4-storyforge.176"
            | "1.4-storyforge.177"
            | "1.4-storyforge.178"
            | "1.4-storyforge.179"
            | "1.4-storyforge.180"
            | "1.4-storyforge.181"
            | "1.4-storyforge.182"
            | "1.4-storyforge.183"
            | "1.4-storyforge.184"
            | "1.4-storyforge.185"
            | "1.4-storyforge.186"
            | "1.4-storyforge.187"
            | "1.4-storyforge.188"
            | "1.4-storyforge.189"
            | "1.4-storyforge.190"
            | "1.4-storyforge.191"
            | "1.4-storyforge.192"
            | "1.4-storyforge.193"
            | "1.4-storyforge.194"
            | "1.4-storyforge.195"
            | "1.4-storyforge.196"
            | "1.4-storyforge.197"
            | "1.4-storyforge.198"
            | "1.4-storyforge.199"
            | "1.4-storyforge.200"
            | "1.4-storyforge.201"
            | "1.4-storyforge.202"
            | "1.4-storyforge.203"
            | "1.4-storyforge.204"
            | "1.4-storyforge.205"
            | "1.4-storyforge.206"
            | "1.4-storyforge.207"
            | "1.4-storyforge.208"
            | "1.4-storyforge.209"
            | "1.4-storyforge.210"
            | "1.4-storyforge.211"
            | "1.4-storyforge.212"
            | "1.4-storyforge.213"
            | "1.4-storyforge.214"
            | "1.4-storyforge.215"
            | "1.4-storyforge.216"
            | "1.4-storyforge.217"
            | "1.4-storyforge.218"
            | "1.4-storyforge.219"
            | "1.4-storyforge.220"
            | "1.4-storyforge.221"
            | "1.4-storyforge.222"
            | "1.4-storyforge.223"
            | "1.4-storyforge.224"
            | "1.4-storyforge.225"
            | "1.4-storyforge.226"
            | "1.4-storyforge.227"
            | "1.4-storyforge.228"
            | "1.4-storyforge.229"
            | "1.4-storyforge.230"
            | "1.4-storyforge.231"
            | "1.4-storyforge.232"
            | "1.4-storyforge.233"
            | "1.4-storyforge.234"
            | "1.4-storyforge.235"
            | "1.4-storyforge.236"
            | "1.4-storyforge.237"
            | "1.4-storyforge.238"
            | "1.4-storyforge.239"
            | "1.4-storyforge.240"
            | "1.4-storyforge.241"
            | "1.4-storyforge.242"
            | "1.4-storyforge.243"
            | "1.4-storyforge.244"
            | "1.4-storyforge.245"
    ) && game.scene_history.iter().any(|scene| {
        matches!(
            scene.as_str(),
            "academy.scene.duel" | "academy.scene.flooded-duel"
        )
    }) {
        game.flags
            .entry("academy.reported-to-ring".to_owned())
            .or_insert(1);
    }
}

pub(super) fn backfill_academy_gate_rumor(game: &mut GameState) {
    if game
        .world
        .as_ref()
        .is_none_or(|world| world.clock.total_minutes < 1)
    {
        return;
    }
    let actor = ContentId::new("academy.actor.iren").expect("valid Academy actor ID");
    let rumor = ContentId::new("academy.rumor.grove-bell").expect("valid Academy rumor ID");
    let variant = ContentId::new("academy.variant.grove-bell").expect("valid Academy variant ID");
    let known = game
        .living_world
        .rumors
        .known_by_actor
        .entry(actor.clone())
        .or_default();
    if known.contains_key(&rumor) {
        return;
    }
    let knowledge = storyforge_core::simulation::RumorKnowledge {
        rumor: rumor.clone(),
        variant,
        heard_from: None,
        heard_at: 1,
        confidence: storyforge_core::simulation::RumorConfidence::Heard,
        repetitions: 0,
    };
    known.insert(rumor, knowledge.clone());
    game.event_log.push(GameEvent::LivingWorld(
        storyforge_core::simulation::LivingWorldEvent::Rumor(Box::new(
            storyforge_core::simulation::RumorEvent::Seeded { actor, knowledge },
        )),
    ));
}

pub(super) fn needs_potioneer_creation_migration(
    academy_upgrade: bool,
    previous: &str,
    current: &str,
) -> bool {
    academy_upgrade
        && (current == "1.4-storyforge.154"
            || (is_recent_academy_ruleset(current) && !is_recent_academy_ruleset(previous)))
}

pub(super) fn migrate_configured_feat_steps(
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

pub(super) fn migrate_skilled_creation_step(payload: &mut SavePayload, catalog: &RulesetCatalog) {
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

pub(super) fn migrate_linguist_creation_step(payload: &mut SavePayload, catalog: &RulesetCatalog) {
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

pub(super) fn migrate_potioneer_creation_step(payload: &mut SavePayload, catalog: &RulesetCatalog) {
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

pub(super) fn backfill_class_feature_grants(
    game: &mut GameState,
    catalog: &RulesetCatalog,
) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let mut changed = false;
    for class in &character.classes {
        let Some(profile) = catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id == class.class_id)
        else {
            continue;
        };
        for feature in profile
            .class_progression
            .iter()
            .filter(|row| row.class_level <= class.level)
            .flat_map(|row| &row.feature_grants)
        {
            if character.features.insert(feature.clone()) {
                character
                    .provenance
                    .entry(feature.as_str().to_owned())
                    .or_default()
                    .push(class.class_id.clone());
                changed = true;
            }
        }
    }
    changed
}

pub(super) fn backfill_srd_slot_recovery(game: &mut GameState, catalog: &RulesetCatalog) {
    let resources = game.character.as_ref().map_or_else(Vec::new, |character| {
        character
            .classes
            .iter()
            .filter_map(|class| {
                let profile = catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == class.class_id)?;
                let recovery = profile.short_rest_slot_recovery.as_ref()?;
                (class.level >= recovery.minimum_class_level).then(|| recovery.resource.clone())
            })
            .collect()
    });
    if resources.is_empty() {
        return;
    }
    backfill_class_feature_grants(game, catalog);
    let Some(character) = game.character.as_mut() else {
        return;
    };
    for resource in resources {
        let granted = catalog.features.iter().any(|feature| {
            character.features.contains(&feature.id) && feature.effects.iter().any(|effect| {
                matches!(effect, AtomicEffect::GrantResource { resource: id, .. } if id == &resource)
            })
        });
        if granted {
            character
                .resources
                .entry(resource)
                .or_insert(CharacterResource {
                    current: 1,
                    maximum: 1,
                });
        }
    }
}

pub(super) fn backfill_feature_recipe_grants(
    game: &mut GameState,
    catalog: &RulesetCatalog,
) -> bool {
    let Some(character) = game.character.as_ref() else {
        return false;
    };
    let mut recipes = std::collections::BTreeSet::new();
    for feature in catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
    {
        recipes.extend(feature.effects.iter().filter_map(|effect| match effect {
            AtomicEffect::LearnRecipe(recipe) => Some(recipe.clone()),
            _ => None,
        }));
    }

    let mut changed = false;
    for recipe in recipes {
        let recipe_added = game.known_recipes.insert(recipe.clone());
        let event_missing = !game.event_log.iter().any(|event| {
            matches!(event, GameEvent::RecipeLearned { recipe: learned } if learned == &recipe)
        });
        if event_missing {
            game.event_log.push(GameEvent::RecipeLearned { recipe });
        }
        changed |= recipe_added || event_missing;
    }
    changed
}

pub(super) fn backfill_sensing_danger_initiative(
    game: &mut GameState,
    catalog: &RulesetCatalog,
) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let Some(feature) = catalog
        .features
        .iter()
        .find(|feature| feature.id.as_str() == "ww.feature.school.divination.sensing-danger")
    else {
        return false;
    };
    if !character.features.contains(&feature.id) {
        return false;
    }
    let Some((target, value)) = feature.effects.iter().find_map(|effect| match effect {
        AtomicEffect::AddModifier { target, value }
            if target.as_str() == "core.derived.initiative" =>
        {
            Some((target, value))
        }
        _ => None,
    }) else {
        return false;
    };
    let sources = character
        .provenance
        .entry(format!("modifier.{target}"))
        .or_default();
    if sources.contains(&feature.id) {
        return false;
    }
    sources.push(feature.id.clone());
    character
        .modifiers
        .entry(target.clone())
        .or_default()
        .push(value.clone());
    true
}

pub(super) fn backfill_tough_feat(game: &mut GameState, catalog: &RulesetCatalog) -> bool {
    let Some(character) = game.character.as_ref() else {
        return false;
    };
    let Some(option) = catalog
        .options
        .iter()
        .find(|option| option.id.as_str() == "ww.feat.tough")
    else {
        return false;
    };
    if !character
        .selections
        .values()
        .flatten()
        .any(|id| id == &option.id)
        || option
            .features
            .iter()
            .all(|id| character.features.contains(id))
    {
        return false;
    }
    let hp_id = ContentId::new("core.resource.hit_points").expect("valid hit point ID");
    let Ok(before) = storyforge_core::derive_character(character, catalog) else {
        return false;
    };
    let Some(previous) = before.resources.get(&hp_id).copied() else {
        return false;
    };
    let mut updated = character.clone();
    if apply_option(&mut updated, option, catalog).is_err() {
        return false;
    }
    let Ok(after) = storyforge_core::derive_character(&updated, catalog) else {
        return false;
    };
    let Some(maximum) = after.resources.get(&hp_id).map(|resource| resource.maximum) else {
        return false;
    };
    let current = game
        .player_character
        .as_ref()
        .map_or(previous.current, |player| player.hp);
    // Preserve existing damage, including a defeated character's zero HP.
    let current = if current <= 0 {
        0
    } else {
        current
            .saturating_add(maximum.saturating_sub(previous.maximum))
            .min(maximum)
    };
    updated
        .resources
        .insert(hp_id, CharacterResource { current, maximum });
    game.character = Some(updated);
    if let Some(player) = game.player_character.as_mut() {
        player.hp = current;
    }
    true
}

pub(super) fn backfill_potioneer_background_grants(
    game: &mut GameState,
    catalog: &RulesetCatalog,
) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    if !character
        .selections
        .values()
        .flatten()
        .any(|selection| selection.as_str() == "ww.background.potioneer")
    {
        return false;
    }
    let Some(kit) = catalog
        .items
        .iter()
        .find(|item| item.id.as_str() == "ww.item.potioneers-kit")
        .map(|item| item.id.clone())
    else {
        return false;
    };

    let mut changed = false;
    if !character.inventory.contains(&kit) {
        character.inventory.push(kit.clone());
        changed = true;
    }
    changed |= character
        .proficiencies
        .entry(ProficiencyDomain::Tool)
        .or_default()
        .insert(kit);
    changed
}

pub(super) fn backfill_school_bonus_spells(game: &mut GameState, catalog: &RulesetCatalog) -> bool {
    let Some(character) = game.character.as_mut() else {
        return false;
    };
    let grants = eligible_bonus_spells(character, catalog);
    let mut added = Vec::new();
    for (_, spell) in grants {
        if !character.spellcasting.known_spells.contains(&spell) {
            character.spellcasting.known_spells.push(spell.clone());
            character.spellcasting.bonus_spells.push(spell.clone());
            added.push(spell);
        }
    }
    if let Some(legacy) = game.player_character.as_mut() {
        for spell in &added {
            if !legacy.spellcasting.known_spells.contains(spell) {
                legacy.spellcasting.known_spells.push(spell.clone());
            }
        }
    }
    !added.is_empty()
}
