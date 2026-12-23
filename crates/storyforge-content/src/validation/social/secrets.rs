//! Checks secrets and their social conditions.

use super::super::{BTreeSet, Diagnostic, LoadedCampaign, Severity};
use super::valid_social_condition;

pub(in crate::validation) fn validate_secrets(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = Some(campaign.root.join("secrets.ron"));
    for source in &campaign.secrets.sources {
        if !scene_ids.contains(source.scene.as_str())
            || source
                .check
                .as_ref()
                .is_some_and(|check| check.stealth.is_some())
            || !source
                .when
                .iter()
                .all(|condition| valid_social_condition(campaign, condition))
            || source
                .check
                .as_ref()
                .and_then(|check| check.skill.as_ref())
                .is_some_and(|skill| {
                    !campaign
                        .ruleset
                        .catalog
                        .skills
                        .iter()
                        .any(|entry| &entry.id == skill)
                })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "secret.invalid-source-reference",
                message: format!(
                    "secret source `{}` references an invalid scene, condition, or skill",
                    source.id
                ),
                path: path.clone(),
            });
        }
    }
    let rules = campaign.relationship_rules().and_then(|relationships| {
        storyforge_core::SecretRules::new(
            campaign.secrets.definitions.clone(),
            campaign.secrets.sources.clone(),
            &relationships,
        )
    });
    if let Err(message) = rules {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "secret.invalid-catalog",
            message,
            path,
        });
    }
}
