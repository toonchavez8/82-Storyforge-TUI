//! Validation for authored additional-opponent combat profiles.

use crate::{ChoiceDefinition, Diagnostic, LoadedCampaign, SceneDefinition, Severity};

/// Validates stable IDs and ruleset references for an additional-opponent roster.
pub(super) fn validate_additional_opponents(
    campaign: &LoadedCampaign,
    scene: &SceneDefinition,
    choice: &ChoiceDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(duel) = &choice.combat else {
        return;
    };
    if !duel.has_valid_additional_opponents() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.invalid-opponent-roster",
            message: format!(
                "choice `{}` in scene `{}` defines an invalid additional-opponent roster",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    if !duel.has_valid_identical_beast_groups() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.invalid-opponent-roster",
            message: format!(
                "choice `{}` in scene `{}` defines an invalid identical-beast group",
                choice.id, scene.id
            ),
            path: None,
        });
    }
    if duel
        .additional_opponents
        .iter()
        .flat_map(|opponent| opponent.saving_throw_modifiers.keys())
        .any(|ability| {
            !campaign
                .ruleset
                .catalog
                .abilities
                .iter()
                .any(|definition| definition.id == *ability)
        })
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "scene.invalid-opponent-roster",
            message: format!(
                "choice `{}` in scene `{}` defines an unknown opponent saving-throw ability",
                choice.id, scene.id
            ),
            path: None,
        });
    }
}
