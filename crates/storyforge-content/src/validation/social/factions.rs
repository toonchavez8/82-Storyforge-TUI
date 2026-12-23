//! Checks faction definitions and quest conditions.

use super::super::{
    BTreeSet, Diagnostic, LoadedCampaign, QuestCondition, SceneCondition, Severity,
};
use super::valid_social_condition;

fn validate_quest_social_conditions(campaign: &LoadedCampaign, diagnostics: &mut Vec<Diagnostic>) {
    for quest in &campaign.quests.quests {
        for condition in quest.conditions() {
            let invalid_faction = match condition {
                QuestCondition::FactionReputationAtLeast { faction, .. } => !campaign
                    .factions
                    .factions
                    .iter()
                    .any(|entry| &entry.id == faction),
                QuestCondition::FactionLeader { faction, group } => {
                    !campaign.factions.factions.iter().any(|entry| {
                        &entry.id == faction
                            && entry.groups.iter().any(|member| &member.id == group)
                    })
                }
                _ => false,
            };
            if invalid_faction {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "quest.unknown-faction",
                    message: format!(
                        "quest `{}` references an invalid faction or subgroup",
                        quest.id
                    ),
                    path: Some(campaign.root.join("quests.ron")),
                });
            }
            if let QuestCondition::CompanionStatus { actor, .. } = condition
                && !campaign
                    .companions
                    .definitions
                    .iter()
                    .any(|entry| &entry.actor == actor)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "quest.unknown-companion",
                    message: format!("quest `{}` references an unknown companion", quest.id),
                    path: Some(campaign.root.join("quests.ron")),
                });
            }
            if let QuestCondition::HasMemory { actor, memory, .. } = condition
                && !campaign
                    .relationships
                    .actions
                    .iter()
                    .any(|action| &action.actor == actor && &action.memory == memory)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "quest.unknown-memory",
                    message: format!(
                        "quest `{}` references an unavailable actor memory",
                        quest.id
                    ),
                    path: Some(campaign.root.join("quests.ron")),
                });
            }
        }
    }
}

pub(in crate::validation) fn validate_factions(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_quest_social_conditions(campaign, diagnostics);
    let path = Some(campaign.root.join("factions.ron"));
    if let Err(message) = storyforge_core::FactionRules::new(
        campaign.factions.factions.clone(),
        campaign.factions.actions.clone(),
    ) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "faction.invalid",
            message,
            path: path.clone(),
        });
    }
    for action in &campaign.factions.actions {
        if !scene_ids.contains(action.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "faction.missing-scene",
                message: format!(
                    "faction action `{}` references unknown scene `{}`",
                    action.id, action.scene
                ),
                path: path.clone(),
            });
        }
    }
    for faction in &campaign.factions.factions {
        if faction.quests.iter().any(|id| {
            !campaign.quests.quests.iter().any(|quest| {
                &quest.id == id && quest.category == storyforge_core::QuestCategory::Faction
            })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "faction.invalid-quest",
                message: format!(
                    "faction `{}` references an unknown or non-faction quest",
                    faction.id
                ),
                path: path.clone(),
            });
        }
    }
    for scene in &campaign.scenes {
        for choice in &scene.choices {
            let valid = choice.condition.as_ref().is_none_or(|condition| {
                matches!(condition, SceneCondition::ResidenceEntryAllowed(_))
                    || valid_social_condition(campaign, condition)
            });
            if !valid {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "social.invalid-condition",
                    message: format!(
                        "choice `{}` in scene `{}` references an invalid social condition",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }
        }
    }
}
