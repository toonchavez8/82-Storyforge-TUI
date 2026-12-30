//! Routes edition-specific SRD fingerprint migrations.

use storyforge_content::LoadedCampaign;

mod dnd_2014;
mod dnd_2024;

pub(crate) use dnd_2014::SRD_2014_WIZARD_CAMPAIGN;
#[cfg(test)]
pub(crate) use dnd_2024::SRD_2024;
pub(crate) use dnd_2024::{
    SRD_2024_FIGHTER_CAMPAIGN, SRD_2024_WIZARD_CAMPAIGN, SRD_2024_WIZARD_PREVIOUS_CAMPAIGN,
};

/// Published ruleset fingerprints accepted as exact save predecessors.
pub(crate) type SrdFingerprints = &'static [(&'static str, &'static str)];

/// Finds the exact campaign predecessor for the matching published ruleset.
pub(crate) fn previous_srd_campaign_fingerprint(
    campaign: &LoadedCampaign,
    ruleset: &str,
) -> String {
    dnd_2014::previous_campaign_fingerprint(campaign, ruleset)
        .or_else(|| dnd_2024::previous_campaign_fingerprint(campaign, ruleset))
        .unwrap_or_else(|| campaign.fingerprint_with_ruleset(ruleset))
}

/// Returns all published ruleset predecessors supported by the loaded edition.
pub(crate) fn previous_srd_fingerprints(
    id: &str,
    ruleset: &storyforge_content::LoadedRuleset,
) -> Option<SrdFingerprints> {
    dnd_2024::previous_fingerprints(id, ruleset)
        .or_else(|| dnd_2014::previous_fingerprints(id, ruleset))
}
