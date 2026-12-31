//! Idempotent state backfills for saves that predate authored runtime data.
//!
//! These migrations only fill missing grants or setup values so existing player
//! progress, damage, and explicit selections remain intact.

use super::super::{
    AtomicEffect, CharacterResource, ContentId, GameEvent, GameState, ProficiencyDomain,
    RulesetCatalog, apply_option, eligible_bonus_spells,
};

pub(in crate::app) fn backfill_signature_spell_resources(game: &mut GameState) -> bool {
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

pub(in crate::app) fn backfill_academy_rain_wraith_setup(game: &mut GameState) -> bool {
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

pub(in crate::app) fn backfill_social_companion_slots(game: &mut GameState) {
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

pub(in crate::app) fn migrate_academy_game(game: &mut GameState, ruleset_version: &str) {
    backfill_academy_rain_wraith_setup(game);
    backfill_academy_gate_rumor(game);
    if academy_ruleset_in_range(ruleset_version, 160, 247)
        && game.scene_history.iter().any(|scene| {
            matches!(
                scene.as_str(),
                "academy.scene.duel" | "academy.scene.flooded-duel"
            )
        })
    {
        game.flags
            .entry("academy.reported-to-ring".to_owned())
            .or_insert(1);
    }
}

/// Recognizes a bounded Academy ruleset release range without listing each patch.
fn academy_ruleset_in_range(version: &str, first: u16, last: u16) -> bool {
    version
        .strip_prefix("1.4-storyforge.")
        .is_some_and(|suffix| {
            suffix.len() == 3
                && suffix
                    .parse::<u16>()
                    .is_ok_and(|number| (first..=last).contains(&number))
        })
}

pub(in crate::app) fn backfill_academy_gate_rumor(game: &mut GameState) {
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

pub(in crate::app) fn backfill_class_feature_grants(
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

pub(in crate::app) fn backfill_srd_slot_recovery(game: &mut GameState, catalog: &RulesetCatalog) {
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

pub(in crate::app) fn backfill_feature_recipe_grants(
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

pub(in crate::app) fn backfill_sensing_danger_initiative(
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

pub(in crate::app) fn backfill_tough_feat(game: &mut GameState, catalog: &RulesetCatalog) -> bool {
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

pub(in crate::app) fn backfill_potioneer_background_grants(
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

pub(in crate::app) fn backfill_school_bonus_spells(
    game: &mut GameState,
    catalog: &RulesetCatalog,
) -> bool {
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
