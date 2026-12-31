//! Apply exact published-pack compatibility gates and update migrated versions.
//!
//! The compatibility check runs before any state backfill so an unknown content
//! revision cannot be silently rewritten as a supported migration.

use super::super::{
    SRD_2014_WIZARD_CAMPAIGN, SRD_2024_FIGHTER_CAMPAIGN, SRD_2024_WIZARD_CAMPAIGN,
    SaveCompatibility, SaveEnvelope, is_compatible_academy_release, is_compatible_embedded_ruleset,
    is_compatible_observatory_release, is_compatible_social_release,
    is_compatible_srd_2024_wizard_campaign_release, is_compatible_tactical_release,
    is_compatible_wands_wizards_patch, update_save_ruleset_origin,
};
use super::backfills::{
    backfill_class_feature_grants, backfill_feature_recipe_grants,
    backfill_potioneer_background_grants, backfill_school_bonus_spells,
    backfill_sensing_danger_initiative, backfill_signature_spell_resources,
    backfill_social_companion_slots, backfill_tough_feat, migrate_academy_game,
};
use super::creation::{
    migrate_configured_feat_steps, migrate_potioneer_creation_step,
    migrate_srd_character_and_creation, needs_potioneer_creation_migration,
};

pub(in crate::app) fn is_recent_academy_ruleset(version: &str) -> bool {
    version
        .strip_prefix("1.4-storyforge.")
        .is_some_and(|suffix| {
            suffix.len() == 3
                && suffix
                    .parse::<u16>()
                    .is_ok_and(|number| (154..=247).contains(&number))
        })
}

pub(in crate::app) fn migrate_published_save_if_needed(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
) -> bool {
    let tactical_upgrade = is_compatible_tactical_release(envelope, compatibility);
    let social_upgrade = is_compatible_social_release(envelope, compatibility);
    let embedded_ruleset_upgrade = is_compatible_embedded_ruleset(envelope, compatibility);
    let observatory_upgrade = is_compatible_observatory_release(envelope, compatibility);
    let wizard_campaign_upgrade =
        is_compatible_srd_2024_wizard_campaign_release(envelope, compatibility);
    let SaveCompatibility {
        campaign_id,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        content_fingerprint,
        previous_srd_fingerprints,
        ruleset_catalog,
    } = compatibility;
    let previous_ruleset_version = &envelope.ruleset_version;
    let academy_upgrade = campaign_id == "academy-demo"
        && ruleset_id == "storyforge.wands-wizards"
        && is_compatible_academy_release(envelope, previous_ruleset_version, ruleset_version);
    let wands_upgrade = academy_upgrade
        || ((campaign_id != "academy-demo" || !is_recent_academy_ruleset(ruleset_version))
            && is_compatible_wands_wizards_patch(
                campaign_id,
                ruleset_id,
                previous_ruleset_version,
                ruleset_version,
            ));
    let srd_upgrade = previous_srd_fingerprints.is_some_and(|predecessors| {
        predecessors.iter().any(|previous| {
            previous_ruleset_version == previous.ruleset_version
                && envelope.ruleset_fingerprint == previous.ruleset_fingerprint
                && envelope.content_fingerprint == previous.campaign_fingerprint
        })
    });
    if !wands_upgrade
        && !srd_upgrade
        && !tactical_upgrade
        && !social_upgrade
        && !embedded_ruleset_upgrade
        && !observatory_upgrade
        && !wizard_campaign_upgrade
    {
        return false;
    }
    if social_upgrade {
        backfill_social_companion_slots(&mut envelope.payload.game);
    }
    if wands_upgrade {
        if needs_potioneer_creation_migration(
            academy_upgrade,
            previous_ruleset_version,
            ruleset_version,
        ) && let Some(catalog) = ruleset_catalog
        {
            migrate_potioneer_creation_step(&mut envelope.payload, catalog);
        }
        if academy_upgrade && let Some(catalog) = ruleset_catalog {
            migrate_configured_feat_steps(
                &mut envelope.payload,
                catalog,
                previous_ruleset_version,
                ruleset_version,
            );
        }
        backfill_signature_spell_resources(&mut envelope.payload.game);
        if let Some(catalog) = ruleset_catalog {
            backfill_school_bonus_spells(&mut envelope.payload.game, catalog);
            backfill_class_feature_grants(&mut envelope.payload.game, catalog);
            backfill_feature_recipe_grants(&mut envelope.payload.game, catalog);
            backfill_potioneer_background_grants(&mut envelope.payload.game, catalog);
            backfill_tough_feat(&mut envelope.payload.game, catalog);
            backfill_sensing_danger_initiative(&mut envelope.payload.game, catalog);
        }
    }
    if srd_upgrade && let Some(catalog) = ruleset_catalog {
        migrate_srd_character_and_creation(
            &mut envelope.payload,
            catalog,
            previous_ruleset_version,
        );
    }
    update_published_campaign_versions(
        envelope,
        compatibility,
        srd_upgrade || wizard_campaign_upgrade,
        observatory_upgrade,
        tactical_upgrade,
    );
    if academy_upgrade {
        migrate_academy_release(envelope, ruleset_version);
    }
    update_save_ruleset_origin(
        envelope,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        content_fingerprint,
    );
    true
}

/// Advance the Academy campaign version and apply its ruleset-specific backfills.
fn migrate_academy_release(envelope: &mut SaveEnvelope, ruleset_version: &str) {
    // The .246 and .247 releases also change Academy-authored content; earlier
    // ruleset-only migrations retain the existing campaign version.
    let campaign_version = if ruleset_version == "1.4-storyforge.247" {
        "0.1.231"
    } else if ruleset_version == "1.4-storyforge.246" {
        "0.1.230"
    } else {
        "0.1.229"
    };
    campaign_version.clone_into(&mut envelope.campaign_version);
    migrate_academy_game(&mut envelope.payload.game, ruleset_version);
}

/// Apply campaign version updates after each release's exact migration gate matched.
fn update_published_campaign_versions(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
    srd_upgrade: bool,
    observatory_upgrade: bool,
    tactical_upgrade: bool,
) {
    update_srd_campaign_version(envelope, compatibility, srd_upgrade);
    if observatory_upgrade {
        "0.1.4".clone_into(&mut envelope.campaign_version);
    }
    update_tactical_campaign_version(envelope, tactical_upgrade);
}

/// Update the Wizard campaign version only after an exact published migration gate matched.
fn update_srd_campaign_version(
    envelope: &mut SaveEnvelope,
    compatibility: SaveCompatibility<'_>,
    exact_migration_accepted: bool,
) {
    let SaveCompatibility {
        campaign_id,
        content_fingerprint,
        ..
    } = compatibility;
    if exact_migration_accepted
        && campaign_id == "srd-2014-wizard"
        && content_fingerprint == SRD_2014_WIZARD_CAMPAIGN
        && matches!(
            envelope.campaign_version.as_str(),
            "0.1.0" | "0.1.1" | "0.1.2"
        )
    {
        "0.1.3".clone_into(&mut envelope.campaign_version);
        return;
    }
    if exact_migration_accepted
        && campaign_id == "srd-2024-wizard"
        && content_fingerprint == SRD_2024_WIZARD_CAMPAIGN
        && (envelope.campaign_version.is_empty()
            || matches!(
                envelope.campaign_version.as_str(),
                "0.1.0"
                    | "0.1.1"
                    | "0.1.2"
                    | "0.1.3"
                    | "0.1.4"
                    | "0.1.5"
                    | "0.1.6"
                    | "0.1.7"
                    | "0.1.8"
                    | "0.1.9"
                    | "0.1.10"
                    | "0.1.11"
                    | "0.1.12"
                    | "0.1.13"
                    | "0.1.14"
                    | "0.1.15"
                    | "0.1.16"
                    | "0.1.17"
                    | "0.1.18"
                    | "0.1.19"
                    | "0.1.20"
                    | "0.1.21"
                    | "0.1.22"
                    | "0.1.23"
                    | "0.1.24"
                    | "0.1.25"
                    | "0.1.26"
                    | "0.1.27"
                    | "0.1.28"
                    | "0.1.29"
                    | "0.1.30"
                    | "0.1.31"
                    | "0.1.32"
                    | "0.1.33"
                    | "0.1.34"
            ))
    {
        "0.1.35".clone_into(&mut envelope.campaign_version);
        return;
    }
    if exact_migration_accepted
        && campaign_id == "srd-2024-fighter"
        && content_fingerprint == SRD_2024_FIGHTER_CAMPAIGN
        && envelope.campaign_version == "0.1.0"
    {
        "0.1.1".clone_into(&mut envelope.campaign_version);
    }
}

/// Advance tactical-demo saves only after their exact published fingerprint matched.
fn update_tactical_campaign_version(envelope: &mut SaveEnvelope, exact_migration_accepted: bool) {
    if exact_migration_accepted {
        "0.1.8".clone_into(&mut envelope.campaign_version);
    }
}
