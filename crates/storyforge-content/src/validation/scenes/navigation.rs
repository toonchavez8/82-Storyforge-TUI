//! Checks scene destinations and ability-check branches.

use crate::{ChoiceDefinition, Diagnostic, LoadedCampaign, SceneDefinition, Severity};
use std::collections::BTreeSet;
use storyforge_core::SceneEffect;

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Every choice in a non-terminal scene should lead somewhere.
    let has_check_target = choice
        .check
        .as_ref()
        .is_some_and(|check| check.success_target.is_some() || check.failure_target.is_some());
    let scene_action = choice
        .combat
        .as_ref()
        .is_some_and(|duel| duel.rest_interruption.is_some())
        || matches!(
            choice.effects.as_slice(),
            [SceneEffect::ObserveInLight { .. }
                | SceneEffect::InspectDrasticDisguise { .. }
                | SceneEffect::MagicalAging { .. }
                | SceneEffect::InteractWithSubstance { .. }
                | SceneEffect::InviteToResidence { .. }
                | SceneEffect::SenseMagic { .. }
                | SceneEffect::InspectMagic { .. }
                | SceneEffect::EndMagicSense]
        );
    if !scene.terminal && choice.target.is_none() && !has_check_target && !scene_action {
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

    validate_checks(campaign, scene, choice, scene_ids, diagnostics);
}

fn validate_checks(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(check) = &choice.check {
        if let Some(skill) = &check.skill
            && !campaign
                .ruleset
                .catalog
                .skills
                .iter()
                .any(|definition| &definition.id == skill)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.missing-check-skill",
                message: format!(
                    "choice `{}` in scene `{}` names unknown check skill `{skill}`",
                    choice.id, scene.id
                ),
                path: None,
            });
        }
        for (branch, target) in [
            ("success", check.success_target.as_ref()),
            ("failure", check.failure_target.as_ref()),
            (
                "partial stealth",
                check
                    .stealth
                    .as_ref()
                    .map(|opening| &opening.partial_target),
            ),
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
        if let Some(stealth) = &check.stealth
            && (!(1..=30).contains(&check.dc)
                || check
                    .tags
                    .contains(&storyforge_core::AbilityCheckTag::Passive)
                || check.success_target.is_none()
                || check.failure_target.is_none()
                || check.success_target == check.failure_target
                || check.success_target.as_ref() == Some(&stealth.partial_target)
                || check.failure_target.as_ref() == Some(&stealth.partial_target))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-stealth-opening",
                message: format!(
                    "choice `{}` in scene `{}` needs an active approach, a detection score from 1 to 30, and three distinct destinations",
                    choice.id, scene.id
                ),
                path: None,
            });
        }
    }
}
