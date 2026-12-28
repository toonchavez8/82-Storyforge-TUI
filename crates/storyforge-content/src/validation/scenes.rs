//! Coordinates validation of scene choices and cross-references.

use crate::{Diagnostic, LoadedCampaign, Severity};
use std::collections::{BTreeMap, BTreeSet};
use storyforge_core::SceneEffect;

mod conditions;
mod duels;
mod effects;
mod navigation;
mod opponents;

use super::scene_rules::{
    validate_magic_sense_scene, validate_magical_aging, validate_substance_interactions,
    validate_visual_observations,
};

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    recipe_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut track_definitions = BTreeMap::new();
    for effect in campaign
        .scenes
        .iter()
        .flat_map(|scene| &scene.choices)
        .flat_map(|choice| &choice.effects)
    {
        if let SceneEffect::StudyCreatureTracks { tracks, .. } = effect
            && (!tracks.is_valid()
                || track_definitions
                    .insert(tracks.creature.as_str(), tracks.as_ref())
                    .is_some_and(|previous| previous != tracks.as_ref()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-creature-tracks",
                message: format!("invalid or conflicting tracks for `{}`", tracks.creature),
                path: None,
            });
        }
    }

    for scene in &campaign.scenes {
        validate_magic_sense_scene(campaign, scene, diagnostics);
        validate_visual_observations(campaign, scene, diagnostics);
        conditions::validate_disguises(campaign, scene, diagnostics);
        validate_magical_aging(campaign, scene, diagnostics);
        validate_substance_interactions(campaign, scene, diagnostics);
        let mut choice_ids = BTreeSet::new();
        for choice in &scene.choices {
            conditions::validate(campaign, scene, choice, &track_definitions, diagnostics);
            duels::validate_setup(campaign, scene, choice, diagnostics);
            // Detect duplicate choice IDs.
            if !choice_ids.insert(choice.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-choice-id",
                    message: format!("scene `{}` repeats choice ID `{}`", scene.id, choice.id),
                    path: None,
                });
            }

            effects::validate(campaign, scene, choice, recipe_ids, diagnostics);
            navigation::validate(campaign, scene, choice, scene_ids, diagnostics);
            duels::validate_routes(campaign, scene, choice, scene_ids, diagnostics);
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
}
