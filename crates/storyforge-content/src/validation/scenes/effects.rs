//! Checks scene effects against the loaded campaign catalogs.

use super::super::social::valid_cipher_effect;
use crate::{ChoiceDefinition, Diagnostic, LoadedCampaign, SceneDefinition, Severity};
use std::collections::BTreeSet;

pub(super) fn validate(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    recipe_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for effect in &choice.effects {
        if !valid_cipher_effect(effect, &campaign.ruleset.catalog) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-cipher",
                message: format!(
                    "choice `{}` in scene `{}` has an invalid cipher effect",
                    choice.id, scene.id
                ),
                path: None,
            });
        }
        if let storyforge_core::SceneEffect::LearnRecipe { recipe } = effect
            && !recipe_ids.contains(recipe.as_str())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.missing-recipe",
                message: format!(
                    "choice `{}` in scene `{}` teaches missing recipe `{recipe}`",
                    choice.id, scene.id
                ),
                path: None,
            });
        }
        if let storyforge_core::SceneEffect::AwardExperience { reward } = effect
            && !campaign
                .ruleset
                .catalog
                .experience
                .awards
                .contains_key(reward)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.missing-experience-award",
                message: format!(
                    "choice `{}` in scene `{}` grants unknown XP reward `{reward}`",
                    choice.id, scene.id
                ),
                path: None,
            });
        }
    }
}
