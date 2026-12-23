//! Checks companion definitions, conversations, and world behavior.

use super::super::{BTreeSet, Diagnostic, LoadedCampaign, SceneCondition, Severity};
use super::valid_social_condition;

fn validate_companion_conversations(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for conversation in &campaign.companions.conversations {
        let trigger_valid = match &conversation.trigger {
            storyforge_core::ConversationTrigger::Hub { scene }
            | storyforge_core::ConversationTrigger::AfterScene { scene } => {
                scene_ids.contains(scene.as_str())
            }
            storyforge_core::ConversationTrigger::SafeShortRest => true,
            storyforge_core::ConversationTrigger::PersonalQuestUpdate { quest } => campaign
                .quests
                .quests
                .iter()
                .any(|entry| &entry.id == quest),
            storyforge_core::ConversationTrigger::BeforeArcTransition { arc } => {
                campaign.progression.as_ref().is_some_and(|definition| {
                    definition.arcs.iter().skip(1).any(|entry| entry.id == *arc)
                })
            }
        };
        if !scene_ids.contains(conversation.scene.as_str()) || !trigger_valid {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "companion.invalid-conversation",
                message: format!(
                    "conversation `{}` references an unknown scene, quest, or arc",
                    conversation.id
                ),
                path: Some(campaign.root.join("companions.ron")),
            });
        }
    }
}

pub(in crate::validation) fn validate_companions(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = Some(campaign.root.join("companions.ron"));
    let rules = campaign.relationship_rules().and_then(|relationships| {
        storyforge_core::CompanionRules::new(
            campaign.companions.definitions.clone(),
            campaign.companions.approvals.clone(),
            &relationships,
        )?
        .with_conversations(campaign.companions.conversations.clone())
    });
    if let Err(message) = rules {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "companion.invalid",
            message,
            path: path.clone(),
        });
    }
    validate_companion_conversations(campaign, scene_ids, diagnostics);
    let catalog = &campaign.ruleset.catalog;
    for companion in &campaign.companions.definitions {
        let valid = scene_ids.contains(companion.recruit_scene.as_str())
            && companion
                .recruit_when
                .iter()
                .all(|condition| valid_social_condition(campaign, condition))
            && companion.personal_quest.as_ref().is_none_or(|quest| {
                campaign
                    .quests
                    .quests
                    .iter()
                    .any(|entry| &entry.id == quest)
            })
            && companion.departure.as_ref().is_none_or(|policy| {
                scene_ids.contains(policy.scene.as_str())
                    && policy
                        .when
                        .iter()
                        .all(|condition| valid_social_condition(campaign, condition))
                    && policy.required_memory.as_ref().is_none_or(|memory| {
                        campaign.relationships.actions.iter().any(|action| {
                            action.actor == companion.actor && &action.memory == memory
                        })
                    })
                    && policy.required_quest.as_ref().is_none_or(|quest| {
                        campaign
                            .quests
                            .quests
                            .iter()
                            .any(|entry| entry.id == quest.quest)
                    })
            })
            && companion
                .inventory
                .stacks()
                .keys()
                .all(|id| catalog.items.iter().any(|item| &item.id == id))
            && companion.inventory.unique_items().values().all(|instance| {
                catalog
                    .items
                    .iter()
                    .any(|item| item.id == instance.definition_id)
            })
            && companion
                .equipment
                .equipped_instances()
                .all(|id| companion.inventory.unique_items().contains_key(&id))
            && companion
                .spellcasting
                .known_spells
                .iter()
                .all(|id| catalog.spells.iter().any(|spell| &spell.id == id))
            && companion
                .spellcasting
                .prepared_spells
                .iter()
                .all(|id| companion.spellcasting.known_spells.contains(id))
            && companion
                .spellcasting
                .slots
                .values()
                .all(|slot| slot.current <= slot.maximum);
        if !valid {
            diagnostics.push(Diagnostic { severity: Severity::Error, code: "companion.invalid-reference",
                message: format!("companion `{}` references an invalid scene, quest, memory, condition, item, or spell", companion.actor), path: path.clone() });
        }
    }
}

pub(in crate::validation) fn validate_companion_world(
    campaign: &LoadedCampaign,
    scenes: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let catalog = &campaign.companions.world;
    let mut report = |message: String| {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "companion-world.invalid",
            message,
            path: Some(campaign.root.join("companions.ron")),
        });
    };
    if let Err(message) = campaign.social_rules()
        && (!catalog.goals.is_empty()
            || !catalog.activities.is_empty()
            || !catalog.arc_rules.is_empty())
    {
        report(message);
    }
    let location_exists = |id: &storyforge_core::ContentId| {
        campaign.world.locations.iter().any(|entry| &entry.id == id)
    };
    for goal in &catalog.goals {
        if !valid_companion_rumors(campaign, &goal.completion)
            || !valid_companion_rumors(campaign, &goal.failure)
        {
            report(format!(
                "goal `{}` references an unknown rumor version",
                goal.id
            ));
        }
        if !goal
            .conditions
            .iter()
            .all(|condition| valid_social_condition(campaign, condition))
        {
            report(format!("goal `{}` has an invalid start condition", goal.id));
        }
        for stage in &goal.stages {
            if !valid_companion_rumors(campaign, &stage.success)
                || !valid_companion_rumors(campaign, &stage.failure)
            {
                report(format!(
                    "goal stage `{}` references an unknown rumor version",
                    stage.id
                ));
            }
            if stage
                .help_scene
                .as_ref()
                .is_some_and(|scene| !scenes.contains(scene.as_str()))
            {
                report(format!(
                    "goal stage `{}` references an unknown scene",
                    stage.id
                ));
            }
            if !catalog.activities.iter().any(|activity| {
                (activity.actors.is_empty() || activity.actors.contains(&goal.actor))
                    && !activity.tags.is_disjoint(&stage.tags)
            }) {
                report(format!(
                    "goal stage `{}` has no matching activity",
                    stage.id
                ));
            }
        }
    }
    for activity in &catalog.activities {
        let permission = activity.conditions.iter().any(|condition| {
            matches!(
                condition,
                SceneCondition::FlagEquals { .. }
                    | SceneCondition::FactionReputationAtLeast { .. }
                    | SceneCondition::FactionLeader { .. }
            )
        });
        if !location_exists(&activity.location)
            || !valid_companion_rumors(campaign, &activity.success)
            || !valid_companion_rumors(campaign, &activity.failure)
            || !activity
                .conditions
                .iter()
                .all(|condition| valid_social_condition(campaign, condition))
            || (activity.risky && !permission)
        {
            report(format!(
                "downtime activity `{}` has an invalid location or permission",
                activity.id
            ));
        }
    }
    for link in &catalog.travel {
        if !location_exists(&link.from) || !location_exists(&link.to) {
            report("companion travel link references an unknown location".into());
        }
    }
    for message in invalid_companion_arc_rules(campaign, scenes) {
        report(message);
    }
}

fn valid_companion_rumors(
    campaign: &LoadedCampaign,
    effects: &[storyforge_core::CompanionWorldEffect],
) -> bool {
    effects.iter().all(|effect| match effect {
        storyforge_core::CompanionWorldEffect::Rumor { rumor, variant } => {
            campaign.living_world.rumors.text(rumor, variant).is_some()
        }
        _ => true,
    })
}

fn invalid_companion_arc_rules(campaign: &LoadedCampaign, scenes: &BTreeSet<&str>) -> Vec<String> {
    let mut errors = Vec::new();
    for rule in &campaign.companions.world.arc_rules {
        let known_arc = |id: &storyforge_core::ContentId| {
            campaign
                .progression
                .as_ref()
                .is_some_and(|progression| progression.arcs.iter().any(|arc| &arc.id == id))
        };
        if !known_arc(&rule.from)
            || !known_arc(&rule.to)
            || rule.effects.iter().any(|effect| {
                matches!(effect,
                storyforge_core::CompanionWorldEffect::Rumor { rumor, variant }
                    if campaign.living_world.rumors.text(rumor, variant).is_none())
            })
            || rule
                .replacement_scene
                .as_ref()
                .is_some_and(|scene| !scenes.contains(scene.as_str()))
        {
            errors.push(format!(
                "goal arc rule for `{}` has an unknown arc or scene",
                rule.goal
            ));
        }
    }
    errors
}
