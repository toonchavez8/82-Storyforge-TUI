use std::collections::{BTreeMap, BTreeSet};

use crate::{
    CreationShopKind, Diagnostic, LoadedCampaign, Severity, schema_version, validate_ruleset,
};

/// Validates a fully loaded campaign and returns every issue that was found.
///
/// Validation intentionally collects all problems instead of stopping at the
/// first one. This gives campaign authors a complete report so they can fix
/// multiple issues in a single iteration.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "campaign validation keeps related content diagnostics together"
)]
pub fn validate_campaign(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    diagnostics.extend(validate_ruleset(&campaign.ruleset));
    if campaign.manifest.rules_profile != campaign.ruleset.manifest.id {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.ruleset-id-mismatch",
            message: format!(
                "campaign selects ruleset `{}` but loaded `{}`",
                campaign.manifest.rules_profile, campaign.ruleset.manifest.id
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    // Ensure the campaign was authored against a schema version
    // that this engine understands.
    if campaign.manifest.schema_version != schema_version() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.unsupported-schema",
            message: format!(
                "schema version {} is not supported",
                campaign.manifest.schema_version
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    // Count how many times each scene ID appears so duplicate
    // identifiers can be reported later.
    let mut scene_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for scene in &campaign.scenes {
        *scene_counts.entry(scene.id.as_str()).or_default() += 1;
    }

    // Every scene ID should be unique.
    for (id, count) in &scene_counts {
        if *count > 1 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.duplicate-id",
                message: format!("scene ID `{id}` appears {count} times"),
                path: None,
            });
        }
    }

    // Build a lookup set to make existence checks inexpensive.
    let scene_ids = scene_counts.keys().copied().collect::<BTreeSet<_>>();

    // Creation markets must point at real arrival scenes and only sell IDs
    // from the catalog section that matches the shop kind.
    let creation_ids = [
        (
            CreationShopKind::Equipment,
            campaign
                .creation
                .equipment_packages
                .iter()
                .map(|option| option.id.as_str())
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Companion,
            campaign
                .creation
                .companions
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Familiar
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Wand,
            campaign
                .creation
                .wands
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Wand
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
    ];

    for market in &campaign.markets {
        if !scene_ids.contains(market.arrival_scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "market.missing-arrival-scene",
                message: format!(
                    "market `{}` targets missing arrival scene `{}`",
                    market.id, market.arrival_scene
                ),
                path: None,
            });
        }

        let mut shop_ids = BTreeSet::new();
        for shop in &market.shops {
            if !shop_ids.insert(shop.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "market.duplicate-shop-id",
                    message: format!("market `{}` repeats shop ID `{}`", market.id, shop.id),
                    path: None,
                });
            }

            if let Some((_, valid_ids)) = creation_ids.iter().find(|(kind, _)| *kind == shop.kind) {
                for item in &shop.inventory {
                    if !valid_ids.contains(item.as_str()) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "market.unknown-inventory-id",
                            message: format!(
                                "shop `{}` sells `{}` outside its catalog section",
                                shop.id, item
                            ),
                            path: None,
                        });
                    }
                }
            }
        }
    }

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

    // Validate every scene independently.
    for scene in &campaign.scenes {
        // Choice IDs only need to be unique within their own scene.
        let mut choice_ids = BTreeSet::new();

        for choice in &scene.choices {
            // Detect duplicate choice IDs.
            if !choice_ids.insert(choice.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-choice-id",
                    message: format!("scene `{}` repeats choice ID `{}`", scene.id, choice.id),
                    path: None,
                });
            }

            // Every choice in a non-terminal scene should lead somewhere.
            let has_check_target = choice.check.as_ref().is_some_and(|check| {
                check.success_target.is_some() || check.failure_target.is_some()
            });
            if !scene.terminal && choice.target.is_none() && !has_check_target {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.choice-missing-target",
                    message: format!(
                        "choice `{}` in scene `{}` has no target",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }

            // If a target is specified, make sure the destination exists.
            if let Some(target) = &choice.target
                && !scene_ids.contains(target.as_str())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.missing-target",
                    message: format!(
                        "choice `{}` in scene `{}` targets missing scene `{}`",
                        choice.id, scene.id, target
                    ),
                    path: None,
                });
            }

            if let Some(check) = &choice.check {
                for (branch, target) in [
                    ("success", check.success_target.as_ref()),
                    ("failure", check.failure_target.as_ref()),
                ] {
                    if let Some(target) = target
                        && !scene_ids.contains(target.as_str())
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "scene.missing-check-target",
                            message: format!(
                                "choice `{}` in scene `{}` has missing {branch} target `{target}`",
                                choice.id, scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }

            // Duel routes must point at real scenes so an encounter can never
            // resolve into an unplayable save state.
            if let Some(combat) = &choice.combat {
                if combat.enemy_hp <= 0
                    || combat.enemy_ac == 0
                    || combat.item_heal <= 0
                    || combat.item_name.trim().is_empty()
                    || !combat.enemy_damage.is_valid()
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "combat.invalid-setup",
                        message: format!(
                            "choice `{}` in scene `{}` has an invalid duel setup",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                for (outcome, target) in [
                    ("victory", combat.victory_target.as_ref()),
                    ("escape", combat.escape_target.as_ref()),
                    ("defeat", combat.defeat_target.as_ref()),
                ] {
                    if let Some(target) = target
                        && !scene_ids.contains(target.as_str())
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "combat.missing-route",
                            message: format!(
                                "choice `{}` in scene `{}` has missing {outcome} route `{target}`",
                                choice.id, scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }
        }

        // Non-terminal scenes should always provide at least one
        // path forward for the player.
        if !scene.terminal && scene.choices.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.no-choices",
                message: format!("nonterminal scene `{}` has no choices", scene.id),
                path: None,
            });
        }
    }

    // Keep the output deterministic so validation results are
    // stable across runs and easier to compare in tests or CI.
    diagnostics.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.code.cmp(right.code))
            .then(left.message.cmp(&right.message))
    });

    diagnostics
}
