//! Cross-reference checks for optional living-world content.

use std::collections::BTreeSet;

use storyforge_core::{
    SceneCondition, WorldClock,
    simulation::{DialogueTimeCondition, RestockPolicy, RestockState},
};

use crate::{Diagnostic, LoadedCampaign, Severity};

pub(crate) fn validate(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let mut issues = Vec::new();
    let mut report = |message| {
        issues.push(Diagnostic {
            severity: Severity::Error,
            code: "living.invalid-definition",
            message,
            path: Some(campaign.root.join("living-world.ron")),
        });
    };
    validate_schedules(campaign, &mut report);
    let activities = validate_calendar(campaign, &mut report);
    validate_restocks(campaign, &mut report);
    validate_shop_hours(campaign, &mut report);
    validate_resources(campaign, &mut report);
    validate_rumors(campaign, &mut report);
    validate_dialogue_times(campaign, &activities, &mut report);
    issues
}

fn validate_rumors(campaign: &LoadedCampaign, report: &mut impl FnMut(String)) {
    let catalog = &campaign.living_world.rumors;
    if (!catalog.definitions.is_empty()
        && (!(1..=64).contains(&catalog.max_per_boundary) || catalog.social_locations.is_empty()))
        || (catalog.definitions.is_empty()
            && (!catalog.seeds.is_empty() || !catalog.evidence.is_empty()))
    {
        report("rumor transmission requires reports and a boundary limit from 1 to 64".into());
    }
    let actor_exists = |id: &storyforge_core::ContentId| {
        campaign
            .living_world
            .schedules
            .iter()
            .any(|entry| &entry.actor == id)
    };
    let faction_exists = |id: &storyforge_core::ContentId| {
        campaign
            .factions
            .factions
            .iter()
            .any(|entry| &entry.id == id)
    };
    let mut evidence_ids = BTreeSet::new();
    for evidence in &catalog.evidence {
        if !evidence_ids.insert(&evidence.id) || evidence.flag.trim().is_empty() {
            report(format!(
                "invalid or duplicate rumor evidence `{}`",
                evidence.id
            ));
        }
    }
    let mut reports = BTreeSet::new();
    let mut variants = BTreeSet::new();
    for definition in &catalog.definitions {
        if !reports.insert(&definition.id)
            || definition.variants.is_empty()
            || definition.spread_percent > 100
            || definition
                .allowed_factions
                .iter()
                .any(|id| !faction_exists(id))
            || definition
                .disproof_evidence
                .iter()
                .any(|id| !evidence_ids.contains(id))
            || definition
                .variants
                .iter()
                .any(|entry| !variants.insert(&entry.id) || entry.text.trim().is_empty())
        {
            report(format!("invalid or duplicate rumor `{}`", definition.id));
        }
    }
    let mut seeds = BTreeSet::new();
    for seed in &catalog.seeds {
        if seed.at_minute == 0
            || !actor_exists(&seed.actor)
            || !seeds.insert((&seed.actor, &seed.rumor))
            || catalog.text(&seed.rumor, &seed.variant).is_none()
        {
            report(format!("invalid rumor seed for `{}`", seed.actor));
        }
    }
    if catalog
        .social_locations
        .iter()
        .any(|id| !campaign.world.locations.iter().any(|entry| &entry.id == id))
        || catalog.actor_factions.iter().any(|(actor, factions)| {
            !actor_exists(actor) || factions.iter().any(|id| !faction_exists(id))
        })
    {
        report("rumor locations or faction memberships reference unknown content".into());
    }
}

fn validate_resources(campaign: &LoadedCampaign, report: &mut impl FnMut(String)) {
    let inventory = campaign.ruleset.inventory_rules().ok();
    let mut ids = BTreeSet::new();
    for node in &campaign.living_world.resources {
        let valid_item = inventory
            .as_ref()
            .and_then(|rules| rules.get(&node.item))
            .is_some_and(|item| item.stack_limit.is_some() && !item.quest_item);
        let valid_policy = !matches!(node.policy, RestockPolicy::OnWorldPhase { .. })
            && node
                .policy
                .due(
                    &RestockState::default(),
                    WorldClock { total_minutes: 0 },
                    WorldClock { total_minutes: 1 },
                    None,
                )
                .is_ok();
        if !ids.insert(&node.id)
            || node.title.trim().is_empty()
            || !campaign
                .world
                .locations
                .iter()
                .any(|location| location.id == node.location)
            || !valid_item
            || !valid_policy
            || node.capacity == 0
            || node.initial_quantity > node.capacity
            || node.harvest_quantity == 0
            || node.harvest_quantity > node.capacity
            || node.restock_amount == 0
        {
            report(format!("invalid or duplicate resource node `{}`", node.id));
        }
    }
}

fn validate_shop_hours(campaign: &LoadedCampaign, report: &mut impl FnMut(String)) {
    let mut shops = BTreeSet::new();
    for hours in &campaign.living_world.shop_hours {
        if !shops.insert(&hours.shop)
            || hours.windows.is_empty()
            || !campaign
                .shops
                .shops
                .iter()
                .any(|shop| shop.id == hours.shop)
            || hours.windows.iter().any(|window| {
                window.weekdays.is_empty() || window.opens >= window.closes || window.closes > 1440
            })
        {
            report(format!(
                "invalid or duplicate opening hours for `{}`",
                hours.shop
            ));
        }
    }
}

fn validate_schedules(campaign: &LoadedCampaign, report: &mut impl FnMut(String)) {
    let location_exists = |id: &storyforge_core::ContentId| {
        campaign.world.locations.iter().any(|item| &item.id == id)
    };
    let mut actors = BTreeSet::new();
    for schedule in &campaign.living_world.schedules {
        if !actors.insert(&schedule.actor)
            || !campaign
                .relationships
                .actors
                .iter()
                .any(|actor| actor.id == schedule.actor)
            || !location_exists(&schedule.default_location)
            || schedule
                .known_when
                .as_ref()
                .is_some_and(|flag| flag.flag.trim().is_empty())
        {
            report(format!(
                "invalid or duplicate schedule for `{}`",
                schedule.actor
            ));
        }
        let mut slots = BTreeSet::new();
        for slot in &schedule.slots {
            if slot.id.is_empty()
                || !slots.insert(&slot.id)
                || slot.weekdays.is_empty()
                || slot.start_minute >= slot.end_minute
                || slot.end_minute > 1440
                || !location_exists(&slot.location)
                || slot
                    .conditions
                    .iter()
                    .any(|condition| condition.flag.trim().is_empty())
            {
                report(format!(
                    "invalid slot `{}` for `{}`",
                    slot.id, schedule.actor
                ));
            }
        }
        for (index, slot) in schedule.slots.iter().enumerate() {
            for other in schedule.slots.iter().skip(index + 1) {
                if slot.priority == other.priority
                    && slot.start_minute < other.end_minute
                    && other.start_minute < slot.end_minute
                    && slot.weekdays.iter().any(|day| other.weekdays.contains(day))
                    && slot.conditions.len() == other.conditions.len()
                    && slot
                        .conditions
                        .iter()
                        .all(|flag| other.conditions.contains(flag))
                {
                    report(format!(
                        "equal-priority slots `{}` and `{}` overlap for `{}`",
                        slot.id, other.id, schedule.actor
                    ));
                }
            }
        }
    }
}

fn validate_calendar<'a>(
    campaign: &'a LoadedCampaign,
    report: &mut impl FnMut(String),
) -> BTreeSet<&'a storyforge_core::ContentId> {
    let location_exists = |id: &storyforge_core::ContentId| {
        campaign.world.locations.iter().any(|item| &item.id == id)
    };
    let mut activities = BTreeSet::new();
    for activity in &campaign.living_world.calendar {
        if !activities.insert(&activity.id)
            || activity.title.trim().is_empty()
            || activity.start_minute >= 1440
            || activity.duration_minutes == 0
            || activity.duration_minutes > 1440
            || (activity.weekdays.is_empty() && activity.specific_days.is_empty())
            || !location_exists(&activity.location)
            || activity
                .known_when
                .as_ref()
                .is_some_and(|flag| flag.flag.trim().is_empty())
            || activity
                .scene
                .as_ref()
                .is_some_and(|id| campaign.scene(id).is_none())
        {
            report(format!(
                "invalid or duplicate calendar activity `{}`",
                activity.id
            ));
        }
    }
    activities
}

fn validate_restocks(campaign: &LoadedCampaign, report: &mut impl FnMut(String)) {
    let mut shops = BTreeSet::new();
    for restock in &campaign.living_world.restocks {
        let shop = campaign
            .shops
            .shops
            .iter()
            .find(|shop| shop.id == restock.shop);
        let valid_policy = !matches!(restock.policy, RestockPolicy::OnWorldPhase { .. })
            && restock
                .policy
                .due(
                    &RestockState::default(),
                    WorldClock { total_minutes: 0 },
                    WorldClock { total_minutes: 1 },
                    None,
                )
                .is_ok();
        if !shops.insert(&restock.shop)
            || shop.is_none()
            || !valid_policy
            || restock.entries.is_empty()
        {
            report(format!(
                "invalid or duplicate restock policy for `{}`",
                restock.shop
            ));
        }
        let mut items = BTreeSet::new();
        for entry in &restock.entries {
            if !items.insert(&entry.item)
                || entry.target_quantity == 0
                || entry.add_per_restock == 0
                || shop.is_none_or(|shop| {
                    !shop
                        .products
                        .iter()
                        .any(|product| product.item == entry.item)
                })
            {
                report(format!(
                    "invalid restock product `{}` for `{}`",
                    entry.item, restock.shop
                ));
            }
        }
    }
}

fn validate_dialogue_times(
    campaign: &LoadedCampaign,
    activities: &BTreeSet<&storyforge_core::ContentId>,
    report: &mut impl FnMut(String),
) {
    for scene in &campaign.scenes {
        for choice in &scene.choices {
            if let Some(SceneCondition::Time(condition)) = &choice.condition {
                let valid = match condition {
                    DialogueTimeCondition::BeforeMinute(minute)
                    | DialogueTimeCondition::AfterMinute(minute) => *minute < 1440,
                    DialogueTimeCondition::DayRange { first, last } => first <= last,
                    DialogueTimeCondition::DuringActivity(id)
                    | DialogueTimeCondition::ActivityCompleted(id) => activities.contains(id),
                    _ => true,
                };
                if !valid {
                    report(format!(
                        "invalid time condition on `{}` in `{}`",
                        choice.id, scene.id
                    ));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn rejects_invalid_rumor_sources_and_references() {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/living-world-demo");
        let mut campaign = crate::load_campaign(&pack).unwrap();
        assert!(super::validate(&campaign).is_empty());
        campaign.living_world.rumors.max_per_boundary = 0;
        campaign.living_world.rumors.seeds[0].at_minute = 0;
        campaign.living_world.rumors.definitions[0].variants[0]
            .text
            .clear();
        let issues = super::validate(&campaign);
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("boundary limit"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("rumor seed"))
        );
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("invalid or duplicate rumor"))
        );
    }

    #[test]
    fn relationship_milestones_require_an_unconditional_fallback() {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/living-world-demo");
        let mut campaign = crate::load_campaign(&pack).unwrap();
        campaign.relationships.milestones[0].fallback_scene =
            Some(storyforge_core::ContentId::new("test.scene.missing").unwrap());
        let issues = crate::validate_campaign(&campaign);
        assert!(
            issues
                .iter()
                .any(|issue| issue.code == "relationship.invalid-milestone-scene")
        );
    }

    #[test]
    fn rejects_overlapping_schedules_and_invalid_shop_hours() {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/living-world-demo");
        let mut campaign = crate::load_campaign(&pack).unwrap();
        let mut overlapping = campaign.living_world.schedules[0].slots[0].clone();
        overlapping.id = "overlap".into();
        campaign.living_world.schedules[0].slots.push(overlapping);
        campaign.living_world.shop_hours[0].windows[0].closes = 480;
        let issues = super::validate(&campaign);
        assert!(issues.iter().any(|issue| issue.message.contains("overlap")));
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("opening hours"))
        );
    }
}
