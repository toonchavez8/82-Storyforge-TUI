//! Checks conditions, tracking, and disguise inspections.

use crate::{ChoiceDefinition, Diagnostic, LoadedCampaign, SceneDefinition, Severity};
use std::collections::BTreeMap;
use storyforge_core::{
    AtomicEffect, CreatureTracks, ProficiencyDomain, SceneCondition, SceneEffect,
};

pub(super) fn validate_disguises(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if let [
            SceneEffect::InspectDrasticDisguise {
                condition, name, ..
            },
        ] = choice.effects.as_slice()
        {
            let valid = !name.is_empty()
                && name.trim() == name
                && name.chars().count() <= 80
                && !name.chars().any(char::is_control)
                && campaign
                    .ruleset
                    .catalog
                    .conditions
                    .iter()
                    .any(|definition| {
                        definition.id == *condition
                            && definition
                                .tags
                                .contains(&storyforge_core::ConditionTag::InspectableDisguise)
                    });
            if !valid
                || choice.check.is_some()
                || choice.combat.is_some()
                || choice.target.is_some()
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-disguise-inspection",
                    message: format!(
                        "choice `{}` must inspect a valid disguise with a named observer",
                        choice.id
                    ),
                    path: None,
                });
            }
        } else if choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::InspectDrasticDisguise { .. }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-disguise-inspection",
                message: format!("choice `{}` must inspect a disguise on its own", choice.id),
                path: None,
            });
        }
    }
}

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    track_definitions: &BTreeMap<&str, &CreatureTracks>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    validate_tracking(campaign, choice, track_definitions, diagnostics);
    if let Some(SceneCondition::ConditionActive(condition)) = &choice.condition
        && !campaign
            .ruleset
            .catalog
            .conditions
            .iter()
            .any(|entry| entry.id == *condition)
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.missing-condition",
            message: format!(
                "choice `{}` in scene `{}` references unknown condition `{condition}`",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    if let Some(SceneCondition::SpeaksLanguage(language)) = &choice.condition
        && !campaign
            .ruleset
            .catalog
            .options
            .iter()
            .flat_map(|option| &option.effects)
            .chain(
                campaign
                    .ruleset
                    .catalog
                    .features
                    .iter()
                    .flat_map(|feature| &feature.effects),
            )
            .any(|effect| {
                matches!(effect, AtomicEffect::GrantProficiency {
                domain: ProficiencyDomain::Language, id
            } if id == language)
            })
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.unknown-language",
            message: format!(
                "choice `{}` in scene `{}` requires language `{language}` which no ruleset option or feature grants",
                choice.id, scene.id
            ),
            path: None,
        });
    }
}

fn validate_tracking(
    campaign: &LoadedCampaign,
    choice: &ChoiceDefinition,
    track_definitions: &BTreeMap<&str, &CreatureTracks>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if choice.check.as_ref().is_some_and(|check| {
        check.tags.iter().any(|tag| {
            matches!(
                tag,
                storyforge_core::AbilityCheckTag::TrackHuntedCreature
                    | storyforge_core::AbilityCheckTag::RecallHuntedCreature
            )
        })
    }) && !matches!(choice.condition, Some(SceneCondition::HuntedCreature(_)))
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.unbound-hunted-check",
            message: format!(
                "choice `{}` must identify the Hunted creature for its check",
                choice.id
            ),
            path: None,
        });
    }
    if let Some(SceneCondition::HuntedCreature(creature)) = &choice.condition
        && !track_definitions.contains_key(creature.as_str())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.missing-creature-tracks",
            message: format!(
                "choice `{}` references unknown creature tracks `{creature}`",
                choice.id
            ),
            path: None,
        });
    }
    if choice
        .effects
        .iter()
        .any(|effect| matches!(effect, SceneEffect::TrackHuntedCreature { .. }))
    {
        let valid = match choice.effects.as_slice() {
            [SceneEffect::TrackHuntedCreature { creature, location }] => {
                location.is_valid()
                    && matches!(&choice.condition, Some(SceneCondition::HuntedCreature(id)) if id == creature)
                    && choice.check.as_ref().is_some_and(|check| {
                        check.ability == storyforge_core::Ability::Wisdom
                            && check
                                .tags
                                .contains(&storyforge_core::AbilityCheckTag::TrackHuntedCreature)
                    })
                    && choice.combat.is_none()
            }
            _ => false,
        };
        if !valid {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-hunted-tracking",
                message: format!("choice `{}` must track the same Hunted creature with a valid location and Wisdom tracking check", choice.id),
                path: None,
            });
        }
    }
    if choice
        .effects
        .iter()
        .any(|effect| matches!(effect, SceneEffect::StudyCreatureTracks { .. }))
    {
        let has_feature = match &choice.condition {
            Some(SceneCondition::HasFeature(id)) => {
                campaign.ruleset.catalog.features.iter().any(|feature| {
                    feature.id == *id
                        && feature
                            .effects
                            .iter()
                            .any(|effect| matches!(effect, AtomicEffect::StudyCreatureTracks))
                })
            }
            _ => false,
        };
        if choice.effects.len() != 1
            || choice.check.is_some()
            || choice.combat.is_some()
            || !has_feature
            || campaign.world.starting_location.is_none()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-track-study",
                message: format!("choice `{}` must offer standalone track study to a feature holder in a world with a clock", choice.id),
                path: None,
            });
        }
    }
}
