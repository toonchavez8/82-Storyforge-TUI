//! Checks world locations, routes, and schedules.

use super::{BTreeSet, Diagnostic, LoadedCampaign, Severity};

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // The manifest's entry scene must point to a real scene.
    if !scene_ids.contains(campaign.manifest.entry_scene.as_str()) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.missing-entry-scene",
            message: format!(
                "entry scene `{}` does not exist",
                campaign.manifest.entry_scene
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    let location_ids = campaign
        .world
        .locations
        .iter()
        .map(|location| location.id.as_str())
        .collect::<BTreeSet<_>>();
    if let Some(starting_location) = &campaign.world.starting_location
        && !location_ids.contains(starting_location.as_str())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "world.missing-starting-location",
            message: format!("world starting location `{starting_location}` does not exist"),
            path: None,
        });
    }
    if let Some(cycle) = campaign.world.lunar_cycle
        && (!cycle.is_valid() || campaign.world.starting_location.is_none())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "world.invalid-lunar-cycle",
            message: "a lunar cycle requires a world clock, a positive cycle, a valid full-moon day, and sunrise before sunset".to_owned(),
            path: None,
        });
    }
    for route in &campaign.world.routes {
        if route.distance == 0 || route.event_slots.len() > route.distance as usize {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "world.invalid-route-distance",
                message: format!("route `{}` has invalid distance or event slots", route.id),
                path: None,
            });
        }
        for (label, location) in [("origin", &route.from), ("destination", &route.to)] {
            if !location_ids.contains(location.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "world.missing-route-location",
                    message: format!(
                        "route `{}` has missing {label} location `{location}`",
                        route.id
                    ),
                    path: None,
                });
            }
        }
        for events in &route.event_slots {
            for event in events {
                if let Some(target) = &event.target_scene
                    && !scene_ids.contains(target.as_str())
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "world.missing-event-scene",
                        message: format!(
                            "travel event `{}` targets missing scene `{target}`",
                            event.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
    for hook in &campaign.world.schedules {
        if let Some(target) = &hook.target_scene
            && !scene_ids.contains(target.as_str())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "world.missing-schedule-scene",
                message: format!(
                    "schedule hook `{}` targets missing scene `{target}`",
                    hook.id
                ),
                path: None,
            });
        }
    }
}
