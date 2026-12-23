//! Plan and advance journeys along authored routes.

use rand::RngCore;

use super::{
    AtomicEffect, ChaCha8Rng, GameEvent, GameState, JourneySetup, RulesetCatalog,
    advance_clock_events, character_has_effect, rejected_command,
};

pub(super) fn travel_segment_minutes(
    state: &GameState,
    ruleset: &RulesetCatalog,
    pace: crate::TravelPace,
    regional_percent: u16,
    difficult_terrain: bool,
) -> u16 {
    let ignores_terrain = character_has_effect(state, ruleset, |effect| {
        matches!(effect, AtomicEffect::IgnoreDifficultTerrainWhileTraveling)
    });
    let percent = if difficult_terrain && !ignores_terrain {
        regional_percent.saturating_mul(2)
    } else {
        regional_percent
    };
    ruleset.travel_pace.as_ref().map_or_else(
        || u16::try_from((u32::from(percent) * 60 / 100).max(1)).unwrap_or(u16::MAX),
        |rules| rules.minutes_per_segment(pace, percent),
    )
}

/// Installs a journey and rolls each populated event slot exactly once.
pub(super) fn start_travel(
    state: &GameState,
    setup: &JourneySetup,
    pace: crate::TravelPace,
    ruleset: &RulesetCatalog,
    regions: &crate::RegionRules,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if !pace.is_normal() && ruleset.travel_pace.is_none() {
        return rejected_command("this ruleset does not support travel paces".into());
    }
    let regional = regions.travel_view(state, &setup.route_id);
    if let Some(reason) = regional.as_ref().and_then(|view| view.blocked.clone()) {
        return rejected_command(reason);
    }
    let Some(world) = &state.world else {
        return vec![GameEvent::CommandRejected {
            reason: "the world has not been initialized".to_owned(),
        }];
    };
    if world.journey.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "a journey is already active".to_owned(),
        }];
    }
    if world.current_location != setup.from {
        return vec![GameEvent::CommandRejected {
            reason: "the journey does not start at the current location".to_owned(),
        }];
    }
    if setup.distance == 0 || setup.event_slots.len() > setup.distance as usize {
        return vec![GameEvent::CommandRejected {
            reason: "the journey distance and event slots are invalid".to_owned(),
        }];
    }

    let mut planned_events = vec![None; setup.distance as usize];
    let mut random_values = 0_u64;
    for (segment, candidates) in setup.event_slots.iter().enumerate() {
        if !candidates.is_empty() {
            if let Some(view) = &regional {
                if view.danger == 0 {
                    continue;
                }
                if view.danger < 10 {
                    let roll = rng.next_u32() % 10;
                    random_values = random_values.saturating_add(1);
                    if roll >= u32::from(view.danger) {
                        continue;
                    }
                }
            }
            let index = (rng.next_u32() as usize) % candidates.len();
            planned_events[segment] = Some(candidates[index].clone());
            random_values = random_values.saturating_add(1);
        }
    }
    let journey = crate::JourneyState {
        setup: setup.clone(),
        pace,
        minutes_per_segment: {
            let percent = regional.as_ref().map_or(100, |view| view.time_percent);
            let minutes =
                travel_segment_minutes(state, ruleset, pace, percent, setup.difficult_terrain);
            (minutes != 60).then_some(minutes)
        },
        progress: 0,
        planned_events,
        triggered_events: std::collections::BTreeSet::new(),
    };
    let mut events = Vec::new();
    if random_values > 0 {
        events.push(GameEvent::RandomValuesConsumed {
            count: random_values,
        });
    }
    events.push(GameEvent::JourneyStarted {
        journey: Box::new(journey),
    });
    events
}

pub(super) fn lunar_boundary_before_end(
    state: &GameState,
    ruleset: &RulesetCatalog,
    minutes: u32,
) -> Option<u32> {
    crate::lunar::lunar_transformation_feature(state.character.as_ref()?, ruleset)?;
    let world = state.world.as_ref()?;
    let night = world.lunar_cycle?.full_moon_night(world.clock)?;
    let now = world.clock.total_minutes;
    let boundary = if now < night.begins.total_minutes {
        night.begins.total_minutes
    } else {
        night.ends.total_minutes
    };
    let remaining = boundary.checked_sub(now)?;
    (remaining > 0 && remaining < u64::from(minutes))
        .then(|| u32::try_from(remaining).ok())
        .flatten()
}

pub(super) fn wait_at_location(
    state: &GameState,
    ruleset: &RulesetCatalog,
    minutes: u32,
) -> Vec<GameEvent> {
    if !(1..=1_440).contains(&minutes) {
        return rejected_command("wait duration must be between 1 and 1440 minutes".to_owned());
    }
    let Some(world) = state.world.as_ref() else {
        return rejected_command("the world has not been initialized".to_owned());
    };
    if world.journey.is_some() || state.combat.is_some() {
        return rejected_command("waiting is unavailable during travel or a duel".to_owned());
    }
    if state.character.is_none() && state.player_character.is_none() {
        return rejected_command("a player character is required before waiting".to_owned());
    }
    advance_clock_events(
        state,
        lunar_boundary_before_end(state, ruleset, minutes).unwrap_or(minutes),
    )
}

/// Advances one segment, resolves its planned event, and completes arrival.
pub(super) fn advance_journey(state: &GameState) -> Vec<GameEvent> {
    let Some(world) = &state.world else {
        return vec![GameEvent::CommandRejected {
            reason: "the world has not been initialized".to_owned(),
        }];
    };
    let Some(journey) = &world.journey else {
        return vec![GameEvent::CommandRejected {
            reason: "there is no active journey".to_owned(),
        }];
    };
    if journey.progress >= journey.setup.distance {
        return vec![GameEvent::CommandRejected {
            reason: "the journey has already reached its destination".to_owned(),
        }];
    }

    let segment = journey.progress;
    let progress = segment.saturating_add(1);
    let mut events =
        advance_clock_events(state, u32::from(journey.minutes_per_segment.unwrap_or(60)));
    events.push(GameEvent::JourneyAdvanced {
        progress,
        distance: journey.setup.distance,
    });
    if let Some(Some(event)) = journey.planned_events.get(segment as usize) {
        events.push(GameEvent::TravelEventTriggered {
            segment,
            event: event.clone(),
        });
        if let Some(key) = &event.flag_key {
            events.push(GameEvent::FlagChanged {
                key: key.clone(),
                value: event.flag_value.unwrap_or_default(),
            });
        }
        if let Some(to) = &event.target_scene {
            events.push(GameEvent::SceneEntered {
                from: state.active_scene.clone(),
                to: to.clone(),
            });
        }
    }
    if progress == journey.setup.distance {
        events.push(GameEvent::TravelCompleted {
            location: journey.setup.to.clone(),
            can_rest: journey.setup.destination_can_rest,
        });
    }
    events
}
