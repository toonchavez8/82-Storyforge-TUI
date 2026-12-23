//! Map rendering and presentation.

use super::{App, quest_clock_display};

pub(super) fn map_deadline_warnings(app: &App, world: &storyforge_core::WorldState) -> Vec<String> {
    let mut actions = Vec::new();
    if world.journey.is_some() {
        let minutes = world
            .journey
            .as_ref()
            .and_then(|journey| journey.minutes_per_segment)
            .unwrap_or(60);
        actions.push(("advance", u64::from(minutes)));
    } else {
        if let Some(route) = app.available_routes().get(app.world_route_selected) {
            let percent = app
                .engine
                .social_rules()
                .regions
                .travel_view(app.engine.state(), &route.id)
                .map_or(100, |view| view.time_percent);
            actions.push((
                "travel",
                u64::from(route.distance)
                    * u64::from(app.travel_segment_minutes(percent, route.difficult_terrain)),
            ));
        }
        if world.can_rest {
            actions.extend([("long rest", 480), ("short rest", 60)]);
        }
        actions.push(("wait", 60));
    }
    let horizon = actions
        .iter()
        .map(|(_, minutes)| *minutes)
        .max()
        .unwrap_or(0);
    app.engine
        .quest_deadlines_crossed_by(horizon)
        .into_iter()
        .filter_map(|quest| {
            let due = quest.deadline_minute?;
            let remaining = due.saturating_sub(world.clock.total_minutes);
            let affected = actions
                .iter()
                .filter(|(_, minutes)| *minutes >= remaining)
                .map(|(name, _)| *name)
                .collect::<Vec<_>>();
            Some(format!(
                "Deadline risk ({}): {} due {}",
                affected.join(", "),
                quest.title,
                quest_clock_display(due)
            ))
        })
        .collect()
}

/// Renders the current location, clock, and deterministic journey progress.
pub(super) fn render_world_map(app: &App) -> String {
    let Some(world) = &app.engine.state().world else {
        return "\nNo world map loaded.".to_owned();
    };
    let mut lines = vec![
        String::new(),
        format!("Location: {}", app.location_title(&world.current_location)),
        format!("Clock: {}", world.clock.display()),
    ];
    lines.extend(map_deadline_warnings(app, world));
    if let Some(campaign) = &app.campaign {
        let state = app.engine.state();
        let present: Vec<_> = campaign
            .living_world
            .schedules
            .iter()
            .filter_map(|schedule| {
                let override_ = state.living_world.overrides.get(&schedule.actor);
                let location =
                    storyforge_core::simulation::resolve_npc_location(schedule, override_, state);
                (location == world.current_location).then(|| {
                    campaign
                        .relationships
                        .actors
                        .iter()
                        .find(|actor| actor.id == schedule.actor)
                        .map_or_else(|| schedule.actor.to_string(), |actor| actor.name.clone())
                })
            })
            .collect();
        if !present.is_empty() {
            lines.push(format!("People here: {}", present.join(", ")));
        }
        if let Ok(activities) = campaign.living_world.upcoming(world.clock, 1440) {
            let known: Vec<_> = activities
                .iter()
                .filter_map(|occurrence| {
                    campaign
                        .living_world
                        .calendar
                        .iter()
                        .find(|entry| entry.id == occurrence.definition && entry.is_known(state))
                        .map(|activity| (occurrence, activity))
                })
                .take(4)
                .collect();
            if !known.is_empty() {
                lines.push("Upcoming activities:".to_owned());
            }
            for (occurrence, activity) in known {
                lines.push(format!(
                    "  {} at {} ({})",
                    activity.title,
                    storyforge_core::WorldClock {
                        total_minutes: occurrence.begins
                    }
                    .display(),
                    app.location_title(&activity.location)
                ));
            }
        }
    }
    if let Some(journey) = &world.journey {
        lines.push(format!(
            "Journey: {} -> {}",
            app.location_title(&journey.setup.from),
            app.location_title(&journey.setup.to)
        ));
        lines.push(format!(
            "Progress: {}/{} hours",
            journey.progress, journey.setup.distance
        ));
    } else {
        lines.push("Journey: none".to_owned());
        if let Some(route) = app.available_routes().get(app.world_route_selected)
            && let Some(view) = app
                .engine
                .social_rules()
                .regions
                .travel_view(app.engine.state(), &route.id)
        {
            lines.push(format!(
                "Route danger {}/10 · time {}%",
                view.danger, view.time_percent
            ));
            if let Some(reason) = view.blocked {
                lines.push(reason);
            }
            for source in view.sources {
                lines.push(format!("  {} ({:+})", source.description, source.amount));
            }
        }
    }
    if let Some(event) = &world.last_travel_event {
        lines.push(format!("Event: {}", event.title));
        lines.push(event.description.clone());
    }
    lines.push(String::new());
    lines.push("Select a route or inspect the actions panel.".to_owned());
    lines.join("\n")
}
