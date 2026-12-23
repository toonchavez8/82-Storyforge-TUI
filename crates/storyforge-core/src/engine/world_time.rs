//! Advance world time and recover daily resources.

use super::{
    CombatTarget, ContentId, GameEvent, GameState, RulesetCatalog, condition_can_live_in_world,
    condition_is_removable, rejected_command,
};

pub(super) fn dismiss_world_condition(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    condition: &ContentId,
) -> Vec<GameEvent> {
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.outcome.is_none())
    {
        return rejected_command("world conditions cannot be dismissed during a duel".to_owned());
    }
    let Some(world) = state.world.as_ref() else {
        return rejected_command("campaign world state is not installed".to_owned());
    };
    if !condition_can_live_in_world(ruleset_catalog, condition)
        || !condition_is_removable(ruleset_catalog, condition)
    {
        return rejected_command(
            "the selected condition is not action-removable in the world".to_owned(),
        );
    }
    let previous_conditions = world.timed_conditions.clone();
    let Some(index) = previous_conditions.iter().position(|active| {
        active.target == CombatTarget::Player
            && active.condition == *condition
            && active.rounds_remaining > 0
    }) else {
        return rejected_command("the selected world condition is not active".to_owned());
    };
    let mut current_conditions = previous_conditions.clone();
    current_conditions.remove(index);
    vec![GameEvent::WorldConditionDismissed {
        condition: condition.clone(),
        previous_conditions,
        current_conditions,
    }]
}

/// Builds clock and schedule events without mutating state.
pub(super) fn advance_clock_events(state: &GameState, minutes: u32) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return Vec::new();
    };
    let next_minute = world.clock.total_minutes.saturating_add(u64::from(minutes));
    let mut events = vec![GameEvent::ClockAdvanced { minutes }];
    for hook in &world.schedules {
        if hook.at_minute <= next_minute && !world.triggered_schedules.contains(&hook.id) {
            events.push(GameEvent::ScheduleHookTriggered { hook: hook.clone() });
            if let Some(key) = &hook.flag_key {
                events.push(GameEvent::FlagChanged {
                    key: key.clone(),
                    value: hook.flag_value.unwrap_or_default(),
                });
            }
            if let Some(to) = &hook.target_scene {
                events.push(GameEvent::SceneEntered {
                    from: state.active_scene.clone(),
                    to: to.clone(),
                });
            }
        }
    }
    events
}

/// Restores owned daily resources when the world clock enters a new day.
pub(super) fn recover_daily_resources(state: &mut GameState, catalog: &RulesetCatalog) {
    let Some(character) = state.character.as_mut() else {
        return;
    };
    for definition in &catalog.resources {
        if definition.recovery.as_deref() == Some("daily")
            && let Some(resource) = character.resources.get_mut(&definition.id)
        {
            resource.current = resource.maximum;
        }
    }
}
