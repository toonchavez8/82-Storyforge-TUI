//! Crafting event replay.

use super::super::{
    ChaCha8Rng, CraftingEvent, CraftingInput, GameEvent, GameState, RuntimeRules,
    append_combat_response, handle_game_crafting_command,
};
use super::{apply_events_with_magic_rules_and_shop_locations, rng_from_state};

pub(in crate::engine) fn replay_craft_inspiration(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::CraftHeroicInspirationChosen {
        recipe,
        die_index,
        resource,
        current_resource,
        ..
    } = events.get(index)?
    else {
        return None;
    };
    let expected = handle_game_crafting_command(
        state,
        rules.inventory,
        rules.ruleset,
        rules.crafting,
        recipe,
        CraftingInput::Inspiration(*die_index),
        &mut rng_from_state(state),
    );
    let end = index.checked_add(expected.len())?;
    if events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let [
        GameEvent::CraftHeroicInspirationChosen { .. },
        replacement,
        GameEvent::Crafting(craft),
        ..,
    ] = expected.as_slice()
    else {
        return None;
    };
    let CraftingEvent::CraftCompleted {
        check: Some(check), ..
    } = craft.as_ref()
    else {
        return None;
    };
    let mut projected = state.clone();
    projected
        .character
        .as_mut()?
        .resources
        .insert(resource.clone(), *current_resource);
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        std::slice::from_ref(replacement),
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    crate::apply_crafting_events(
        &mut projected.inventory,
        rules.inventory,
        std::slice::from_ref(craft.as_ref()),
    )
    .ok()?;
    projected.rng_counter = projected
        .rng_counter
        .saturating_add(u64::try_from(check.dice.dice.len()).ok()?);
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &expected[3..],
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    *state = projected;
    Some(expected.len())
}

pub(in crate::engine) fn replay_craft_completion(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    recipe: &crate::ContentId,
    input: CraftingInput,
) -> Option<usize> {
    let mut replay_rng = rng_from_state(state);
    let expected = handle_game_crafting_command(
        state,
        runtime_rules.inventory,
        runtime_rules.ruleset,
        runtime_rules.crafting,
        recipe,
        input,
        &mut replay_rng,
    );
    let end = index.checked_add(expected.len())?;
    if events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let Some(GameEvent::Crafting(validated_event)) = expected.first() else {
        return None;
    };
    crate::apply_crafting_events(
        &mut state.inventory,
        runtime_rules.inventory,
        std::slice::from_ref(validated_event.as_ref()),
    )
    .ok()?;
    if let CraftingEvent::CraftCompleted {
        check: Some(check), ..
    } = validated_event.as_ref()
    {
        if let Some(index) = check.foresight_index {
            state.foresight_rolls.remove(index);
        } else {
            state.rng_counter = state
                .rng_counter
                .saturating_add(u64::try_from(check.dice.dice.len()).unwrap_or(u64::MAX));
        }
    }
    apply_events_with_magic_rules_and_shop_locations(
        state,
        &expected[1..],
        runtime_rules.inventory,
        runtime_rules.loot,
        runtime_rules.ruleset,
        runtime_rules.magic,
        runtime_rules.shop_locations,
        runtime_rules.quests,
        &runtime_rules.social.regions,
    );
    Some(expected.len())
}

pub(in crate::engine) fn plan_item_use(
    state: &GameState,
    runtime_rules: &RuntimeRules<'_>,
    instance: crate::ItemInstanceId,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, GameState), String> {
    let mut projected = state.clone();
    let item_event =
        if crate::consumable::is_stabilizing_item(state, runtime_rules.ruleset, instance) {
            let resolution = crate::consumable::consume_stabilizing(
                &mut projected,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                instance,
            )?;
            crate::ItemEvent::ItemStabilized(Box::new(resolution))
        } else if crate::consumable::is_magical_remedy(state, runtime_rules.ruleset, instance) {
            let resolution = crate::consumable::consume_magical_remedy(
                &mut projected,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                instance,
            )?;
            crate::ItemEvent::ItemConditionRemoved(Box::new(resolution))
        } else if crate::consumable::is_timed_condition_item(state, runtime_rules.ruleset, instance)
        {
            let resolution = crate::consumable::consume_timed_condition(
                &mut projected,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                instance,
            )?;
            crate::ItemEvent::ItemTimedConditionApplied(Box::new(resolution))
        } else {
            let resolution = crate::consumable::consume(
                &mut projected,
                runtime_rules.ruleset,
                runtime_rules.inventory,
                instance,
                rng,
            )?;
            crate::ItemEvent::ItemUsed(Box::new(resolution))
        };
    let events = vec![GameEvent::Item(Box::new(item_event))];
    let events = append_combat_response(events, &projected, runtime_rules.ruleset, rng, true)?;
    Ok((events, projected))
}

pub(in crate::engine) fn replay_item_use(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    instance: crate::ItemInstanceId,
) -> Option<usize> {
    let mut rng = rng_from_state(state);
    let (expected, mut projected) = plan_item_use(state, runtime_rules, instance, &mut rng).ok()?;
    let end = index.checked_add(expected.len())?;
    if events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &expected[1..],
        runtime_rules.inventory,
        runtime_rules.loot,
        runtime_rules.ruleset,
        runtime_rules.magic,
        runtime_rules.shop_locations,
        runtime_rules.quests,
        &runtime_rules.social.regions,
    );
    *state = projected;
    Some(expected.len())
}
