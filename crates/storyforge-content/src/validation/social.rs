//! Shared social checks and the campaign's social validators.

use super::{LoadedCampaign, SceneCondition, SceneEffect};

mod companions;
mod factions;
mod relationships;
mod secrets;

pub(super) use companions::{validate_companion_world, validate_companions};
pub(super) use factions::validate_factions;
pub(super) use relationships::validate_relationships;
pub(super) use secrets::validate_secrets;

fn valid_social_condition(campaign: &LoadedCampaign, condition: &SceneCondition) -> bool {
    match condition {
        SceneCondition::ResidenceEntryAllowed(_) => false,
        SceneCondition::HasFeature(feature) => campaign
            .ruleset
            .catalog
            .features
            .iter()
            .any(|entry| &entry.id == feature),
        SceneCondition::HasMemory { actor, memory, .. }
        | SceneCondition::MemoryCountAtLeast { actor, memory, .. } => {
            campaign
                .relationships
                .actions
                .iter()
                .any(|action| &action.actor == actor && &action.memory == memory)
                && !matches!(
                    condition,
                    SceneCondition::MemoryCountAtLeast { minimum: 0, .. }
                )
        }
        SceneCondition::MemoryEmotion { actor, emotion } => {
            campaign.relationships.actions.iter().any(|action| {
                &action.actor == actor
                    && campaign
                        .relationships
                        .memories
                        .iter()
                        .any(|memory| memory.id == action.memory && memory.emotion == *emotion)
            })
        }
        SceneCondition::AttitudeAtLeast { actor, band } => {
            campaign.relationships.actors.iter().any(|entry| {
                &entry.id == actor
                    && entry
                        .attitude
                        .thresholds
                        .iter()
                        .any(|threshold| threshold.band == *band)
            })
        }
        SceneCondition::FactionReputationAtLeast { faction, minimum } => {
            (-100..=100).contains(minimum)
                && campaign
                    .factions
                    .factions
                    .iter()
                    .any(|entry| &entry.id == faction)
        }
        SceneCondition::FactionLeader { faction, group } => {
            campaign.factions.factions.iter().any(|entry| {
                &entry.id == faction && entry.groups.iter().any(|member| &member.id == group)
            })
        }
        _ => true,
    }
}

pub(super) fn valid_cipher_effect(
    effect: &SceneEffect,
    catalog: &storyforge_core::RulesetCatalog,
) -> bool {
    match effect {
        SceneEffect::DiscoverCipher { cipher } => cipher.is_valid_for(catalog),
        SceneEffect::GrantCipherAccess { method, .. } => {
            *method == storyforge_core::CipherAccess::Taught
        }
        _ => true,
    }
}
