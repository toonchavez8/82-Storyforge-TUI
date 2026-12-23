//! Replays time travel events.

use super::super::super::{
    CombatTarget, GameEvent, advance_clock_events, condition_can_live_in_world,
    condition_is_removable, decrement_timed_conditions, recover_daily_resources,
    set_player_hit_points, target_hit_points, validate_ritual_spell_cast,
};
use super::{ReplayContext, ReplayStep, apply_events_with_magic_rules_and_shop_locations};

#[expect(
    clippy::too_many_lines,
    reason = "keeps related event validation and state updates together"
)]
pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    _event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let inventory_rules = context.inventory_rules;
    let loot_rules = context.loot_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let magic_rules = context.magic_rules;
    let shop_locations = context.shop_locations;
    let quest_rules = context.quest_rules;
    let regions = context.regions;
    match event {
        GameEvent::RandomValuesConsumed { count } => {
            state.rng_counter = state.rng_counter.saturating_add(*count);
        }
        GameEvent::RitualCastingTimeElapsed {
            spell,
            previous_minute,
            current_minute,
            clock_events,
        } => {
            let Some(world) = state.world.as_ref() else {
                return ReplayStep::SkipCleanup;
            };
            if world.clock.total_minutes != *previous_minute
                || previous_minute.checked_add(1) != Some(*current_minute)
                || validate_ritual_spell_cast(state, ruleset_catalog, magic_rules, spell).is_err()
                || advance_clock_events(state, 1) != *clock_events
            {
                return ReplayStep::SkipCleanup;
            }
            let mut projected = state.clone();
            apply_events_with_magic_rules_and_shop_locations(
                &mut projected,
                clock_events,
                inventory_rules,
                loot_rules,
                ruleset_catalog,
                magic_rules,
                shop_locations,
                quest_rules,
                regions,
            );
            if projected
                .world
                .as_ref()
                .is_some_and(|world| world.clock.total_minutes == *current_minute)
            {
                *state = projected;
            }
        }
        GameEvent::ClockAdvanced { minutes } => {
            if state.world.is_some()
                && let Some(character) = state.character.as_mut()
            {
                let rate = crate::aging::natural_age_rate(character, ruleset_catalog);
                character
                    .age
                    .advance(*minutes, ruleset_catalog.aging_year_days, rate);
            }
            let previous_lunar = state.character.as_ref().map(|character| {
                crate::lunar_recovery_effects(character, ruleset_catalog, state.world.as_ref())
            });
            if let Some(world) = state.world.as_mut() {
                let previous_day = world.clock.day();
                world.clock.total_minutes = world
                    .clock
                    .total_minutes
                    .saturating_add(u64::from(*minutes));
                let elapsed_rounds = u16::try_from(minutes.saturating_mul(10)).unwrap_or(u16::MAX);
                decrement_timed_conditions(
                    &mut world.timed_conditions,
                    elapsed_rounds,
                    ruleset_catalog,
                );
                if world.clock.day() > previous_day {
                    recover_daily_resources(state, ruleset_catalog);
                }
            }
            let lunar_changed = state.character.as_ref().is_some_and(|character| {
                previous_lunar.as_ref()
                    != Some(&crate::lunar_recovery_effects(
                        character,
                        ruleset_catalog,
                        state.world.as_ref(),
                    ))
            });
            if lunar_changed
                && let Ok((current, maximum)) =
                    target_hit_points(state, ruleset_catalog, CombatTarget::Player)
                && current > maximum
            {
                set_player_hit_points(state, maximum);
            }
        }
        GameEvent::WorldConditionDismissed {
            condition,
            previous_conditions,
            current_conditions,
        } => {
            let Some(world) = state.world.as_ref() else {
                return ReplayStep::SkipCleanup;
            };
            if state
                .combat
                .as_ref()
                .is_some_and(|combat| combat.outcome.is_none())
                || world.timed_conditions != *previous_conditions
                || !condition_can_live_in_world(ruleset_catalog, condition)
                || !condition_is_removable(ruleset_catalog, condition)
            {
                return ReplayStep::SkipCleanup;
            }
            let Some(index) = previous_conditions.iter().position(|active| {
                active.target == CombatTarget::Player
                    && active.condition == *condition
                    && active.rounds_remaining > 0
            }) else {
                return ReplayStep::SkipCleanup;
            };
            let mut expected_conditions = previous_conditions.clone();
            expected_conditions.remove(index);
            if expected_conditions == *current_conditions
                && let Some(world) = state.world.as_mut()
            {
                world.timed_conditions.clone_from(current_conditions);
            }
        }
        GameEvent::JourneyStarted { journey } => {
            state.magic_sense = None;
            state.visual_observation = None;
            state.hunted_tracking = None;
            if let Some(world) = state.world.as_mut() {
                world.journey = Some((**journey).clone());
                world.last_travel_event = None;
            }
        }
        GameEvent::JourneyAdvanced { progress, .. } => {
            if let Some(world) = state.world.as_mut()
                && let Some(journey) = world.journey.as_mut()
            {
                journey.progress = *progress;
            }
        }
        GameEvent::TravelEventTriggered { segment, event } => {
            if let Some(world) = state.world.as_mut() {
                world.last_travel_event = Some(event.clone());
                if let Some(journey) = world.journey.as_mut() {
                    journey.triggered_events.insert(*segment);
                }
            }
        }
        GameEvent::ScheduleHookTriggered { hook } => {
            if let Some(world) = state.world.as_mut() {
                world.triggered_schedules.insert(hook.id.clone());
            }
        }
        GameEvent::TravelCompleted { location, can_rest } => {
            if let Some(world) = state.world.as_mut() {
                world.current_location = location.clone();
                world.can_rest = *can_rest;
                world.journey = None;
            }
        }

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
