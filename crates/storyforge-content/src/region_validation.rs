//! Cross-reference checks for regional content.

use storyforge_core::{ContentId, RegionEffectKind};

use crate::{Diagnostic, LoadedCampaign, Severity};

#[expect(
    clippy::too_many_lines,
    reason = "regional cross-reference diagnostics are grouped by content type"
)]
pub(crate) fn validate(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let catalog = &campaign.factions.regional;
    let mut issues = Vec::new();
    let mut report = |message: String| {
        issues.push(Diagnostic {
            severity: Severity::Error,
            code: "region.invalid-reference",
            message,
            path: Some(campaign.root.join("factions.ron")),
        });
    };
    let location_exists =
        |id: &ContentId| campaign.world.locations.iter().any(|entry| &entry.id == id);
    let scene_exists = |id: &ContentId| campaign.scenes.iter().any(|entry| &entry.id == id);
    let tag_exists = |id: &ContentId| catalog.routes.iter().any(|route| route.tags.contains(id));
    for region in &catalog.regions {
        if region.locations.iter().any(|id| !location_exists(id)) {
            report(format!(
                "region `{}` references an unknown location",
                region.id
            ));
        }
        for effect in &region.effects {
            let valid = match &effect.kind {
                RegionEffectKind::Skill { skill, .. } => campaign
                    .ruleset
                    .catalog
                    .skills
                    .iter()
                    .any(|entry| &entry.id == skill),
                RegionEffectKind::ShopPrice { shop, .. } => {
                    campaign.shops.shops.iter().any(|entry| &entry.id == shop)
                }
                RegionEffectKind::TravelTime { tag, .. }
                | RegionEffectKind::Danger { tag, .. }
                | RegionEffectKind::BlockRoute { tag } => tag_exists(tag),
                RegionEffectKind::Mission { quest } => campaign
                    .quests
                    .quests
                    .iter()
                    .any(|entry| &entry.id == quest),
                RegionEffectKind::Permission { .. } => true,
            };
            if !valid {
                report(format!(
                    "regional effect `{}` references unknown content",
                    effect.id
                ));
            }
        }
    }
    for action in &catalog.actions {
        if !scene_exists(&action.scene) {
            report(format!(
                "regional action `{}` references an unknown scene",
                action.id
            ));
        }
    }
    for income in &catalog.incomes {
        if income
            .claim_location
            .as_ref()
            .is_some_and(|id| !location_exists(id))
        {
            report(format!(
                "income `{}` references an unknown claim location",
                income.id
            ));
        }
    }
    for asset in &catalog.assets {
        if asset.route_tags.iter().any(|tag| !tag_exists(tag)) {
            report(format!(
                "travel asset `{}` references an unknown route tag",
                asset.id
            ));
        }
    }
    for policy in &catalog.routes {
        let route = campaign
            .world
            .routes
            .iter()
            .find(|route| route.id == policy.route);
        if route.is_none() {
            report(format!(
                "regional policy references unknown route `{}`",
                policy.route
            ));
        }
        if let Some(fallback) = &policy.fallback_route {
            let alternative = campaign
                .world
                .routes
                .iter()
                .find(|route| &route.id == fallback);
            let safe = catalog
                .routes
                .iter()
                .find(|entry| &entry.route == fallback)
                .is_some_and(|entry| {
                    entry.required_permission.is_none()
                        && !catalog.regions.iter().any(|region| {
                            region.id == entry.region
                                && region.effects.iter().any(|effect| {
                                    matches!(&effect.kind,
                        RegionEffectKind::BlockRoute { tag } if entry.tags.contains(tag))
                                })
                        })
                });
            if !safe
                || !route.zip(alternative).is_some_and(|(route, alternative)| {
                    route.from == alternative.from && route.to == alternative.to
                })
            {
                report(format!(
                    "route `{}` needs an accessible alternative with the same endpoints",
                    policy.route
                ));
            }
        }
    }
    issues
}
