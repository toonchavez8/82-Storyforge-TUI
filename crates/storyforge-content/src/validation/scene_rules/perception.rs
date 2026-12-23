//! Checks authored observations, magic senses, and other scene actions.

use super::super::{
    AtomicEffect, BTreeMap, BTreeSet, Diagnostic, LoadedCampaign, SceneCondition, SceneEffect,
    Severity,
};

pub(in crate::validation) fn validate_magical_aging(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if !choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::MagicalAging { .. }))
        {
            continue;
        }
        let valid = matches!(
            choice.effects.as_slice(),
            [SceneEffect::MagicalAging { effect }] if effect.is_valid_for(&campaign.ruleset.catalog)
        );
        if !valid || choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-magical-aging",
                message: format!("choice `{}` in `{}` requires one valid magical aging effect without a check, duel, or target", choice.id, scene.id),
                path: None,
            });
        }
    }
}

pub(in crate::validation) fn validate_substance_interactions(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if !choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::InteractWithSubstance { .. }))
        {
            continue;
        }
        let valid = matches!(
            choice.effects.as_slice(),
            [SceneEffect::InteractWithSubstance { substance, .. }]
                if campaign.ruleset.catalog.items.iter().any(|item| &item.id == substance)
        );
        if !valid || choice.check.is_some() || choice.combat.is_some() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-substance-interaction",
                message: format!("choice `{}` in `{}` must interact with one known substance without a check or duel", choice.id, scene.id),
                path: None,
            });
        }
    }
}

pub(in crate::validation) fn validate_visual_observations(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for choice in &scene.choices {
        if let Some(check) = &choice.check {
            let sight_count = check
                .tags
                .iter()
                .filter(|tag| matches!(tag, storyforge_core::AbilityCheckTag::SightInLight { .. }))
                .count();
            let observer_sunlight_count = check
                .tags
                .iter()
                .filter(|tag| {
                    matches!(
                        tag,
                        storyforge_core::AbilityCheckTag::ObserverInDirectSunlight
                    )
                })
                .count();
            if (observer_sunlight_count > 0 && (sight_count != 1 || observer_sunlight_count != 1))
                || (sight_count > 0
                    && (sight_count != 1
                        || check.ability != storyforge_core::Ability::Wisdom
                        || check.skill.is_none()))
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.invalid-sight-check",
                    message: format!(
                        "choice `{}` needs one light condition and a Wisdom skill",
                        choice.id
                    ),
                    path: None,
                });
            }
        }
        if !choice
            .effects
            .iter()
            .any(|effect| matches!(effect, SceneEffect::ObserveInLight { .. }))
        {
            continue;
        }
        let valid = matches!(choice.effects.as_slice(),
            [SceneEffect::ObserveInLight { subject, .. }] if subject.is_valid());
        if !valid
            || choice.check.is_some()
            || choice.combat.is_some()
            || choice.target.is_some()
            || campaign.world.starting_location.is_none()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-visual-observation",
                message: format!(
                    "choice `{}` must be a standalone observation with complete descriptions",
                    choice.id
                ),
                path: None,
            });
        }
    }
}

pub(in crate::validation) fn validate_magic_sense_scene(
    campaign: &LoadedCampaign,
    scene: &crate::SceneDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut sources = BTreeMap::new();
    for choice in &scene.choices {
        for effect in &choice.effects {
            if let SceneEffect::SenseMagic { sources: entries } = effect {
                let mut ids = BTreeSet::new();
                for source in entries {
                    if !source.is_valid()
                        || !ids.insert(&source.id)
                        || sources
                            .insert(&source.id, source)
                            .is_some_and(|old| old != source)
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "scene.invalid-magic-source",
                            message: format!(
                                "scene `{}` has invalid or conflicting magic sources",
                                scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }
        }
    }
    for choice in &scene.choices {
        let valid = match choice.effects.as_slice() {
            [SceneEffect::SenseMagic { .. }] => {
                matches!(&choice.condition, Some(SceneCondition::HasFeature(id)) if
                    campaign.ruleset.catalog.features.iter().any(|feature| &feature.id == id
                        && feature.effects.iter().any(|effect| matches!(effect, AtomicEffect::SenseMagic { .. }))))
            }
            [SceneEffect::InspectMagic { source }] => {
                matches!(&choice.condition, Some(SceneCondition::MagicSensed(id)) if id == source)
                    && sources.get(source).is_some_and(|entry| entry.visible)
            }
            [SceneEffect::EndMagicSense] => {
                matches!(choice.condition, Some(SceneCondition::MagicSenseActive))
            }
            _ if choice.effects.iter().any(|effect| {
                matches!(
                    effect,
                    SceneEffect::SenseMagic { .. }
                        | SceneEffect::InspectMagic { .. }
                        | SceneEffect::EndMagicSense
                )
            }) =>
            {
                false
            }
            _ => continue,
        };
        if !valid || choice.check.is_some() || choice.combat.is_some() || choice.target.is_some() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-magic-sense",
                message: format!(
                    "choice `{}` must use a standalone, feature-gated magic sense action",
                    choice.id
                ),
                path: None,
            });
        }
    }
}
