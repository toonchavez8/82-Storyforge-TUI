//! Checks authored tactical encounter references.

use super::{Diagnostic, LoadedCampaign, Severity};

pub(super) fn validate_tactical_retrievals(
    campaign: &LoadedCampaign,
    duel: &storyforge_core::DuelSetup,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(tactics) = duel
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
    else {
        return;
    };
    for objective in &tactics.objectives {
        if let storyforge_core::CombatObjectiveKind::RetrieveItem { item, .. } = &objective.kind
            && !campaign.ruleset.catalog.items.iter().any(|definition| {
                definition.id == *item
                    && definition
                        .inventory
                        .as_ref()
                        .is_some_and(|rules| rules.stack_limit.is_some())
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.invalid-retrieval-item",
                message: format!(
                    "objective `{}` in encounter `{}` requires a stackable inventory item `{item}`",
                    objective.id, duel.encounter_id
                ),
                path: None,
            });
        }
    }
}
