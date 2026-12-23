use std::collections::BTreeMap;

use crate::{
    AtomicEffect, CharacterAggregate, CharacterError, ContentId, DerivedCharacter, Equipment,
    Inventory, RulesetCatalog, WorldState, derive_character_with_equipment,
};

/// Temporary effects from the character's active lunar recovery features.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LunarRecoveryEffects {
    /// Ability penalties and the corresponding saves that roll with Disadvantage.
    pub ability_penalties: BTreeMap<ContentId, u8>,
    /// Exhaustion levels that cannot be removed while recovery is active.
    pub exhaustion_levels: u8,
}

/// Returns the temporary alignment while a full-moon transformation is active.
#[must_use]
pub fn lunar_transformation_alignment<'a>(
    character: &CharacterAggregate,
    catalog: &'a RulesetCatalog,
    world: Option<&WorldState>,
) -> Option<&'a str> {
    let world = world?;
    if !world.lunar_cycle?.is_full_moon_night(world.clock) {
        return None;
    }
    lunar_transformation_feature(character, catalog)
}

pub(crate) fn lunar_transformation_feature<'a>(
    character: &CharacterAggregate,
    catalog: &'a RulesetCatalog,
) -> Option<&'a str> {
    catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| feature.effects.iter())
        .find_map(|effect| match effect {
            AtomicEffect::LunarTransformation { alignment } => Some(alignment.as_str()),
            _ => None,
        })
}

/// Resolves lunar recovery from the current campaign clock and active features.
/// Overlapping effects use the greatest penalty and exhaustion for each field.
#[must_use]
pub fn lunar_recovery_effects(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    world: Option<&WorldState>,
) -> LunarRecoveryEffects {
    let Some(world) = world else {
        return LunarRecoveryEffects::default();
    };
    let Some(cycle) = world.lunar_cycle else {
        return LunarRecoveryEffects::default();
    };
    let mut result = LunarRecoveryEffects::default();
    for feature in catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
    {
        for effect in &feature.effects {
            if let AtomicEffect::LunarRecovery {
                ability,
                score_penalty,
                exhaustion_levels,
                days_after,
            } = effect
                && cycle.is_recovery_day(world.clock, *days_after)
            {
                let penalty = result.ability_penalties.entry(ability.clone()).or_default();
                *penalty = (*penalty).max(*score_penalty);
                result.exhaustion_levels = result.exhaustion_levels.max(*exhaustion_levels);
            }
        }
    }
    result
}

/// Returns stored exhaustion plus any unremovable lunar recovery levels.
#[must_use]
pub fn effective_exhaustion_levels(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    world: Option<&WorldState>,
) -> u8 {
    let levels = character
        .exhaustion_levels
        .saturating_add(lunar_recovery_effects(character, catalog, world).exhaustion_levels);
    catalog
        .exhaustion
        .as_ref()
        .map_or(levels, |rules| levels.min(rules.maximum_level))
}

/// Derives the effective character sheet using equipment and temporary lunar
/// penalties. Source scores and stored exhaustion remain unchanged.
///
/// # Errors
/// Returns an error when equipment or a derived formula is invalid.
pub fn derive_character_in_world(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    inventory: &Inventory,
    equipment: &Equipment,
    world: Option<&WorldState>,
) -> Result<DerivedCharacter, CharacterError> {
    let conditions = world.map_or(&[][..], |world| world.timed_conditions.as_slice());
    derive_character_with_conditions(character, catalog, inventory, equipment, world, conditions)
}

/// Derives a character using the active world or duel conditions in the game state.
///
/// # Errors
/// Returns an error when equipment or a derived formula is invalid.
pub fn derive_character_in_state(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    state: &crate::GameState,
) -> Result<DerivedCharacter, CharacterError> {
    let conditions = state.combat.as_ref().map_or_else(
        || {
            state
                .world
                .as_ref()
                .map_or(&[][..], |world| world.timed_conditions.as_slice())
        },
        |combat| combat.conditions.as_slice(),
    );
    derive_character_with_conditions(
        character,
        catalog,
        &state.inventory,
        &state.equipment,
        state.world.as_ref(),
        conditions,
    )
}

fn derive_character_with_conditions(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    inventory: &Inventory,
    equipment: &Equipment,
    world: Option<&WorldState>,
    conditions: &[crate::CombatCondition],
) -> Result<DerivedCharacter, CharacterError> {
    let effects = lunar_recovery_effects(character, catalog, world);
    let mut projected = character.clone();
    for (ability, penalty) in effects.ability_penalties {
        if let Some(score) = projected.abilities.get_mut(&ability) {
            *score = score.saturating_sub(i16::from(penalty));
        }
    }
    for floor in &catalog.condition_ability_score_floors {
        if conditions.iter().any(|active| {
            active.target == crate::CombatTarget::Player
                && active.rounds_remaining > 0
                && active.condition == floor.condition
        }) && let Some(score) = projected.abilities.get_mut(&floor.ability)
        {
            *score = (*score).max(i16::from(floor.minimum));
        }
    }
    let mut derived = derive_character_with_equipment(&projected, catalog, inventory, equipment)?;
    let knows_direction = catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .any(|effect| matches!(effect, AtomicEffect::KnowNorthAndDaylight));
    derived.direction_knowledge = knows_direction.then(|| crate::DirectionKnowledge {
        next_solar_event: world.and_then(|world| world.lunar_cycle?.next_solar_event(world.clock)),
    });
    derived.exhaustion_levels = effective_exhaustion_levels(character, catalog, world);
    derived.lunar_alignment =
        lunar_transformation_alignment(character, catalog, world).map(str::to_owned);
    Ok(derived)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AbilityDefinition, ExhaustionRules, FeatureDefinition, LunarCycle, WorldClock};

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    #[test]
    fn direction_knowledge_is_feature_driven_and_uses_the_world_clock() {
        let feature = id("test.feature.direction");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Direction".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::KnowNorthAndDaylight],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        let mut world = WorldState::new(id("test.location"), true, vec![]);
        world.lunar_cycle = Some(LunarCycle {
            cycle_days: 28,
            full_moon_day: 0,
            sunset_minute: 1_080,
            sunrise_minute: 360,
        });
        let derive = |character: &CharacterAggregate, world: &WorldState| {
            derive_character_in_world(
                character,
                &catalog,
                &Inventory::default(),
                &Equipment::default(),
                Some(world),
            )
            .unwrap()
        };
        assert!(derive(&character, &world).direction_knowledge.is_none());
        character.features.insert(feature);
        world.clock.total_minutes = 359;
        let knowledge = derive(&character, &world).direction_knowledge.unwrap();
        assert_eq!(knowledge.next_solar_event.unwrap().minutes_until, 1);
        world.clock.total_minutes = 360;
        assert_eq!(
            derive(&character, &world)
                .direction_knowledge
                .unwrap()
                .next_solar_event
                .unwrap()
                .event,
            crate::SolarEvent::Sunset
        );
        world.lunar_cycle = None;
        assert_eq!(
            derive(&character, &world)
                .direction_knowledge
                .unwrap()
                .next_solar_event,
            None
        );
    }

    #[test]
    fn recovery_projects_scores_and_exhaustion_without_changing_source() {
        let constitution = id("core.ability.constitution");
        let feature = id("test.feature.lunar");
        let mut catalog = RulesetCatalog::default();
        catalog.abilities.push(AbilityDefinition {
            id: constitution.clone(),
            title: "Constitution".into(),
            abbreviation: "CON".into(),
            minimum: 1,
            maximum: 20,
        });
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Lunar".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![AtomicEffect::LunarRecovery {
                ability: constitution.clone(),
                score_penalty: 3,
                exhaustion_levels: 2,
                days_after: 3,
            }],
        });
        catalog.exhaustion = Some(ExhaustionRules {
            maximum_level: 6,
            death_level: 6,
            long_rest_recovery_levels: 1,
            long_rest_requires_food_and_drink: false,
            penalties: vec![],
        });
        let mut character = CharacterAggregate::new(id("test.ruleset"), "test".into());
        character.abilities.insert(constitution.clone(), 12);
        character.features.insert(feature);
        character.exhaustion_levels = 1;
        let original = character.clone();
        let mut world = WorldState::new(id("test.location"), true, vec![]);
        world.lunar_cycle = Some(LunarCycle {
            cycle_days: 28,
            full_moon_day: 0,
            sunset_minute: 1080,
            sunrise_minute: 360,
        });
        let derive = |world: &WorldState| {
            derive_character_in_world(
                &character,
                &catalog,
                &Inventory::default(),
                &Equipment::default(),
                Some(world),
            )
            .unwrap()
        };
        assert_eq!(derive(&world).ability_scores[&constitution], 12);
        world.clock = WorldClock {
            total_minutes: 1080,
        };
        let recovering = derive(&world);
        assert_eq!(recovering.ability_scores[&constitution], 9);
        assert_eq!(recovering.ability_modifiers[&constitution], -1);
        assert_eq!(recovering.exhaustion_levels, 3);
        world.clock.total_minutes = 4 * 1440;
        assert_eq!(derive(&world).ability_scores[&constitution], 12);
        assert_eq!(derive(&world).exhaustion_levels, 1);
        assert_eq!(character, original);
    }
}
