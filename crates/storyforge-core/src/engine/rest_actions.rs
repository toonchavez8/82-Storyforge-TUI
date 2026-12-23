//! Plan long and short rests.

use super::{
    Ability, BTreeMap, GameEvent, GameState, InventoryRules, RulesetCatalog, ability_modifier,
    advance_clock_events, configured_ability_modifier, configured_derived_value,
    derive_current_character, effective_exhaustion_levels, long_rest_recovery_snapshots,
    lunar_boundary_before_end, rejected_command, rest_exhaustion_recovery,
    short_rest_recovery_snapshots,
};

/// Resolves a rest action and all schedule hooks crossed by the rest period.
pub(super) fn rest(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return vec![GameEvent::CommandRejected {
            reason: "the world has not been initialized".to_owned(),
        }];
    };
    if world.journey.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "travel must be completed before resting".to_owned(),
        }];
    }
    if state.combat.is_some() {
        return rejected_command("a long rest is unavailable during a duel".to_owned());
    }
    if !world.can_rest {
        return vec![GameEvent::CommandRejected {
            reason: "this location does not permit rest".to_owned(),
        }];
    }
    if state.player_character.is_none() && state.character.is_none() {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required before resting".to_owned(),
        }];
    }
    if let Some(minutes) = lunar_boundary_before_end(state, ruleset_catalog, 480) {
        return advance_clock_events(state, minutes);
    }
    let exhaustion_recovery = rest_exhaustion_recovery(state, ruleset_catalog, inventory_rules);
    let mut rested_state = state.clone();
    if let Some(world) = rested_state.world.as_mut() {
        world.clock.total_minutes = world.clock.total_minutes.saturating_add(480);
    }
    if let (Some(character), Some((_, levels))) =
        (rested_state.character.as_mut(), exhaustion_recovery.levels)
    {
        character.exhaustion_levels = levels;
    }
    let derived = match derive_current_character(&rested_state, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let constitution_modifier =
        match configured_ability_modifier(derived.as_ref(), Ability::Constitution) {
            Ok(Some(modifier)) => modifier,
            Ok(None) => state.player_character.as_ref().map_or(0, |character| {
                i16::from(ability_modifier(character.abilities.constitution))
            }),
            Err(reason) => return rejected_command(reason),
        };
    let mut max_hp = configured_derived_value(derived.as_ref(), "core.derived.max_hit_points")
        .unwrap_or_else(|| 8 + i32::from(constitution_modifier))
        .max(0);
    let exhaustion_level = rested_state.character.as_ref().map_or(0, |character| {
        effective_exhaustion_levels(character, ruleset_catalog, rested_state.world.as_ref())
    });
    max_hp = ruleset_catalog.exhaustion.as_ref().map_or(max_hp, |rules| {
        rules.maximum_hit_points_at_level(exhaustion_level, max_hp)
    });
    let mut events = advance_clock_events(state, 480);
    let (resources, spell_slots) =
        long_rest_recovery_snapshots(state, ruleset_catalog, derived.as_ref());
    events.extend(exhaustion_recovery.provision_events);
    events.push(GameEvent::Rested {
        hp: max_hp,
        previous_exhaustion_levels: exhaustion_recovery.levels.map(|(previous, _)| previous),
        exhaustion_levels: exhaustion_recovery.levels.map(|(_, current)| current),
        provisions: exhaustion_recovery.provisions,
        resources,
        spell_slots,
        temporary_spell_slots: BTreeMap::new(),
    });
    events
}

pub(super) fn short_rest(state: &GameState, ruleset_catalog: &RulesetCatalog) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return rejected_command("the world has not been initialized".to_owned());
    };
    if world.journey.is_some() {
        return rejected_command("travel must be completed before resting".to_owned());
    }
    if state.combat.is_some() {
        return rejected_command("a short rest is unavailable during a duel".to_owned());
    }
    if !world.can_rest {
        return rejected_command("this location does not permit rest".to_owned());
    }
    if state.player_character.is_none() && state.character.is_none() {
        return rejected_command("a player character is required before resting".to_owned());
    }
    if let Some(minutes) = lunar_boundary_before_end(state, ruleset_catalog, 60) {
        return advance_clock_events(state, minutes);
    }
    let derived = match derive_current_character(state, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let resources = short_rest_recovery_snapshots(state, ruleset_catalog, derived.as_ref());
    let mut events = advance_clock_events(state, 60);
    events.push(GameEvent::ShortRested { resources });
    events
}
