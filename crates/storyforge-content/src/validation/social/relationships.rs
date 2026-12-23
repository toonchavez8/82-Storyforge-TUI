//! Checks relationships and their milestones.

use super::super::{BTreeSet, Diagnostic, LoadedCampaign, SceneEffect, Severity};
use super::valid_cipher_effect;

pub(in crate::validation) fn validate_relationships(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let path = Some(campaign.root.join("relationships.ron"));
    if let Err(message) = campaign.relationship_rules() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "relationship.invalid",
            message,
            path: path.clone(),
        });
    }
    for action in &campaign.relationships.actions {
        if !scene_ids.contains(action.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "relationship.missing-scene",
                message: format!(
                    "relationship action `{}` references unknown scene `{}`",
                    action.id, action.scene
                ),
                path: path.clone(),
            });
        }
    }
    for profile in &campaign.relationships.gifts {
        if !scene_ids.contains(profile.scene.as_str())
            || campaign.world.starting_location.is_none()
            || profile.location.as_ref().is_some_and(|location| {
                !campaign
                    .world
                    .locations
                    .iter()
                    .any(|entry| &entry.id == location)
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "relationship.invalid-gift-scene",
                message: format!(
                    "gift profile for `{}` needs a valid scene, world clock, and optional location",
                    profile.actor
                ),
                path: path.clone(),
            });
        }
    }
    validate_relationship_milestones(campaign, scene_ids, diagnostics, path.as_ref());
    if campaign.world.starting_location.is_none()
        && campaign.relationships.memories.iter().any(|memory| {
            matches!(
                memory.repeat,
                storyforge_core::MemoryRepeat::AfterMinutes(_)
            ) || memory.expires_after_minutes.is_some()
        })
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "relationship.missing-clock",
            message: "time-based memories require a campaign world clock".into(),
            path,
        });
    }
}

fn validate_relationship_milestones(
    campaign: &LoadedCampaign,
    scene_ids: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
    path: Option<&std::path::PathBuf>,
) {
    for milestone in &campaign.relationships.milestones {
        let scene = campaign
            .scenes
            .iter()
            .find(|scene| scene.id == milestone.scene);
        let valid_fallback = milestone.fallback_scene.as_ref().is_none_or(|fallback| {
            scene.is_some_and(|scene| {
                scene.choices.iter().any(|choice| {
                    choice.target.as_ref() == Some(fallback)
                        && !choice.hidden
                        && !choice.disabled
                        && choice.condition.is_none()
                        && choice.check.is_none()
                        && choice.combat.is_none()
                })
            }) && scene_ids.contains(fallback.as_str())
        });
        if !scene_ids.contains(milestone.source_scene.as_str())
            || scene.is_none()
            || !valid_fallback
            || milestone.location.as_ref().is_some_and(|location| {
                !campaign
                    .world
                    .locations
                    .iter()
                    .any(|entry| &entry.id == location)
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "relationship.invalid-milestone-scene",
                message: format!("milestone `{}` needs valid scenes, location, and an unconditional fallback route", milestone.id),
                path: path.cloned(),
            });
        }
        for effect in &milestone.effects {
            let valid = match effect {
                SceneEffect::SetFlag { key, .. } | SceneEffect::AddFlag { key, .. } => {
                    !key.trim().is_empty()
                }
                SceneEffect::DiscoverCipher { .. } | SceneEffect::GrantCipherAccess { .. } => {
                    valid_cipher_effect(effect, &campaign.ruleset.catalog)
                }
                SceneEffect::LearnRecipe { recipe } => campaign
                    .recipes
                    .recipes
                    .iter()
                    .any(|entry| &entry.id == recipe),
                SceneEffect::AwardExperience { reward } => campaign
                    .ruleset
                    .catalog
                    .experience
                    .awards
                    .contains_key(reward),
                SceneEffect::MagicalAging { .. }
                | SceneEffect::InteractWithSubstance { .. }
                | SceneEffect::InviteToResidence { .. }
                | SceneEffect::StudyCreatureTracks { .. }
                | SceneEffect::TrackHuntedCreature { .. }
                | SceneEffect::ObserveInLight { .. }
                | SceneEffect::InspectDrasticDisguise { .. }
                | SceneEffect::SenseMagic { .. }
                | SceneEffect::InspectMagic { .. }
                | SceneEffect::EndMagicSense => false,
            };
            if !valid {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "relationship.invalid-milestone-effect",
                    message: format!("milestone `{}` has an invalid effect", milestone.id),
                    path: path.cloned(),
                });
            }
        }
    }
}
