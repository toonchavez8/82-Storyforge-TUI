//! Checks campaign arcs, endings, and their references.

use super::{BTreeSet, Diagnostic, LoadedCampaign, Severity};

fn campaign_condition_error(
    campaign: &LoadedCampaign,
    condition: &storyforge_core::CampaignCondition,
) -> Option<String> {
    use storyforge_core::CampaignCondition;
    match condition {
        CampaignCondition::QuestState { quest, .. }
            if !campaign
                .quests
                .quests
                .iter()
                .any(|entry| entry.id == *quest) =>
        {
            Some(format!("unknown quest `{quest}`"))
        }
        CampaignCondition::CompanionStatus { actor, .. }
            if !campaign
                .companions
                .definitions
                .iter()
                .any(|entry| entry.actor == *actor) =>
        {
            Some(format!("unknown companion `{actor}`"))
        }
        CampaignCondition::ConversationStarted(id)
            if !campaign
                .companions
                .conversations
                .iter()
                .any(|entry| entry.id == *id) =>
        {
            Some(format!("unknown companion conversation `{id}`"))
        }
        _ => None,
    }
}

pub(super) fn validate_campaign_progression(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let Some(definition) = &campaign.progression else {
        return Vec::new();
    };
    let path = Some(campaign.root.join("arcs.ron"));
    let mut diagnostics = Vec::new();
    let mut report = |message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "campaign.invalid-progression",
            message,
            path: path.clone(),
        });
    };
    if let Err(reason) = storyforge_core::CampaignRules::new(definition.clone()) {
        report(reason);
    }
    if definition
        .arcs
        .first()
        .is_none_or(|arc| arc.id.as_str() != campaign.manifest.starting_arc)
    {
        report("the first arc must match the manifest's starting arc".into());
    }
    let mut unlocked = BTreeSet::new();
    for arc in &definition.arcs {
        unlocked.extend(arc.location_packs.iter());
        for scene in std::iter::once(&arc.entry_scene).chain(&arc.safe_scenes) {
            if campaign.scene(scene).is_none() {
                report(format!(
                    "arc `{}` references unknown scene `{scene}`",
                    arc.id
                ));
            }
            if let Some(pack) = definition
                .location_packs
                .iter()
                .find(|pack| pack.scenes.contains(scene))
                && !unlocked.contains(&pack.id)
            {
                report(format!("arc `{}` requires locked scene `{scene}`", arc.id));
            }
        }
        for condition in arc.enter_when.iter().chain(&arc.complete_when).chain(
            arc.faction_variants
                .iter()
                .flat_map(|variant| &variant.when),
        ) {
            if let Some(error) = campaign_condition_error(campaign, condition) {
                report(format!("arc `{}`: {error}", arc.id));
            }
        }
        for error in arc_faction_errors(campaign, arc) {
            report(error);
        }
    }
    for pack in &definition.location_packs {
        for scene in &pack.scenes {
            if campaign.scene(scene).is_none() {
                report(format!(
                    "pack `{}` references unknown scene `{scene}`",
                    pack.id
                ));
            }
        }
        for location in &pack.locations {
            if !campaign
                .world
                .locations
                .iter()
                .any(|entry| entry.id == *location)
            {
                report(format!(
                    "pack `{}` references unknown location `{location}`",
                    pack.id
                ));
            }
        }
    }
    for decision in &definition.decisions {
        if campaign.scene(&decision.scene).is_none() {
            report(format!(
                "decision `{}` references unknown scene `{}`",
                decision.id, decision.scene
            ));
        }
    }
    for ending in &definition.endings {
        for error in ending_reference_errors(campaign, ending) {
            report(error);
        }
    }
    diagnostics
}

fn arc_faction_errors(
    campaign: &LoadedCampaign,
    arc: &storyforge_core::CampaignArc,
) -> Vec<String> {
    arc.faction_variants
        .iter()
        .filter(|variant| {
            !campaign.factions.factions.iter().any(|faction| {
                faction.id == variant.faction
                    && faction
                        .groups
                        .iter()
                        .any(|group| group.id == variant.leader)
            })
        })
        .map(|variant| {
            format!(
                "arc `{}` references unknown faction leadership `{} / {}`",
                arc.id, variant.faction, variant.leader
            )
        })
        .collect()
}

fn ending_reference_errors(
    campaign: &LoadedCampaign,
    ending: &storyforge_core::EndingDefinition,
) -> Vec<String> {
    let mut errors = Vec::new();
    for scene in [&ending.scene, &ending.final_scene] {
        if campaign.scene(scene).is_none() {
            errors.push(format!(
                "ending `{}` references unknown scene `{scene}`",
                ending.id
            ));
        }
    }
    for entry in &ending.companion_epilogues {
        if !campaign
            .companions
            .definitions
            .iter()
            .any(|companion| companion.actor == entry.actor)
        {
            errors.push(format!(
                "ending `{}` references unknown companion `{}`",
                ending.id, entry.actor
            ));
        }
    }
    for entry in &ending.faction_epilogues {
        if !campaign
            .factions
            .factions
            .iter()
            .any(|faction| faction.id == entry.faction)
        {
            errors.push(format!(
                "ending `{}` references unknown faction `{}`",
                ending.id, entry.faction
            ));
        }
    }
    for condition in &ending.eligible_when {
        if let Some(error) = campaign_condition_error(campaign, condition) {
            errors.push(format!("ending `{}`: {error}", ending.id));
        }
    }
    errors
}
