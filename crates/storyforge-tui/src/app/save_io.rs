//! Coordinates durable save files, exact compatibility checks, and recovery.
//!
//! The save envelope and migrations remain owned by the parent application
//! module. This module owns filesystem paths, backup rotation, and recovery so
//! those I/O rules stay together without changing save serialization.

use std::{
    fs,
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use storyforge_content::LoadedCampaign;
use storyforge_core::{GameEvent, GameState};

use super::{
    LEGACY_SAVE_SCHEMA_VERSION, LEGACY_VERSIONED_SAVE_SCHEMA_VERSION, LoadedSave,
    PREVIOUS_SAVE_SCHEMA_VERSION, PreviousSrdFingerprint, Result, SAVE_SCHEMA_VERSION,
    SCHEMA_EIGHT_SAVE_SCHEMA_VERSION, SCHEMA_FIVE_SAVE_SCHEMA_VERSION,
    SCHEMA_FOUR_SAVE_SCHEMA_VERSION, SCHEMA_NINE_SAVE_SCHEMA_VERSION,
    SCHEMA_SEVEN_SAVE_SCHEMA_VERSION, SCHEMA_SIX_SAVE_SCHEMA_VERSION,
    SCHEMA_THREE_SAVE_SCHEMA_VERSION, SaveCompatibility, SaveEnvelope,
    add_academy_inscription_shop, add_academy_potion_supplies, apply_academy_experience_upgrade,
    apply_academy_market_upgrade, decode_compatible_save, previous_srd_campaign_fingerprint,
    previous_srd_fingerprints, upgrade_academy_special_stock,
};
pub(super) fn save_path(campaign: &LoadedCampaign) -> PathBuf {
    campaign.root.join(".storyforge-save.ron")
}

pub(super) fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name(".storyforge-save.ron.bak")
}

pub(super) fn temp_path(path: &Path) -> PathBuf {
    path.with_file_name(".storyforge-save.ron.tmp")
}

fn recovery_path(path: &Path) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let file_name = path.file_name().map_or_else(
        || "save".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    path.with_file_name(format!("{file_name}.corrupt-{timestamp}"))
}

pub(super) fn archive_save(path: &Path) -> Option<PathBuf> {
    if !path.exists() {
        return None;
    }
    let archived = recovery_path(path);
    fs::rename(path, &archived).ok().map(|()| archived)
}

/// Loads a save, migrating legacy data and recovering from a bad primary file.
pub(super) fn load_save(campaign: &LoadedCampaign) -> Result<LoadedSave> {
    let mut save = load_save_from_paths(campaign)?;
    if save.needs_rewrite
        && let Some(envelope) = save.envelope.as_mut()
        && synchronize_lunar_cycle(&mut envelope.payload.game, campaign.world.lunar_cycle)
    {
        save.needs_rewrite = true;
    }
    if save.needs_rewrite
        && let Some(envelope) = save.envelope.as_mut()
    {
        apply_academy_market_upgrade(&mut envelope.payload.game, campaign)?;
        upgrade_academy_special_stock(&mut envelope.payload.game, campaign)?;
        add_academy_potion_supplies(&mut envelope.payload.game, campaign)?;
        add_academy_inscription_shop(&mut envelope.payload.game, campaign)?;
        apply_academy_experience_upgrade(&mut envelope.payload.game, campaign)?;
    }
    Ok(save)
}

fn synchronize_lunar_cycle(
    game: &mut GameState,
    cycle: Option<storyforge_core::LunarCycle>,
) -> bool {
    let Some(world) = game.world.as_mut() else {
        return false;
    };
    if world.lunar_cycle == cycle {
        return false;
    }
    world.lunar_cycle = cycle;
    // The calendar is static campaign data. Keep the installation event in
    // sync with the migrated snapshot so replay starts with the same calendar.
    for event in &mut game.event_log {
        if let GameEvent::WorldInstalled { world } = event {
            world.lunar_cycle = cycle;
        }
    }
    true
}

fn load_save_from_paths(campaign: &LoadedCampaign) -> Result<LoadedSave> {
    let path = save_path(campaign);
    let backup = backup_path(&path);
    if path.exists()
        && let Ok(text) = fs::read_to_string(&path)
        && let Ok(envelope) = ron::from_str::<SaveEnvelope>(&text)
        && envelope.campaign_id == campaign.manifest.id
        && let Err(pack) = campaign
            .campaign_rules()
            .map_err(color_eyre::eyre::Report::msg)?
            .validate_saved_packs(&envelope.payload.game)
    {
        color_eyre::eyre::bail!(
            "Campaign pack `{pack}` is missing or changed. Restore the matching pack to resume. The save was left in place."
        );
    }
    let ruleset_id = campaign.ruleset.manifest.id.to_string();
    let previous_srd = previous_srd_fingerprints(&ruleset_id, &campaign.ruleset)
        .unwrap_or_default()
        .iter()
        .map(
            |(ruleset_version, ruleset_fingerprint)| PreviousSrdFingerprint {
                ruleset_version,
                ruleset_fingerprint,
                campaign_fingerprint: previous_srd_campaign_fingerprint(
                    campaign,
                    ruleset_fingerprint,
                ),
            },
        )
        .collect::<Vec<_>>();
    let compatibility = SaveCompatibility {
        campaign_id: &campaign.manifest.id,
        content_fingerprint: &campaign.fingerprint,
        ruleset_id: &ruleset_id,
        ruleset_version: &campaign.ruleset.manifest.version,
        ruleset_fingerprint: &campaign.ruleset.fingerprint,
        previous_srd_fingerprints: (!previous_srd.is_empty()).then_some(&previous_srd),
        ruleset_catalog: Some(&campaign.ruleset.catalog),
    };

    if path.exists()
        && let Some(incompatible) = preserve_incompatible_save(&path, &backup, compatibility)
    {
        return Ok(incompatible);
    }

    if path.exists() {
        return load_existing_primary(&path, &backup, compatibility);
    }

    if let Some(recovered) = recover_backup(&path, &backup, compatibility)? {
        return Ok(recovered);
    }

    Ok(LoadedSave {
        envelope: None,
        notice: None,
        needs_rewrite: false,
        protected: false,
    })
}

fn load_existing_primary(
    path: &Path,
    backup: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Result<LoadedSave> {
    match read_compatible_save(path, compatibility) {
        Ok((envelope, migrated)) => Ok(LoadedSave {
            envelope: Some(envelope),
            notice: None,
            needs_rewrite: migrated,
            protected: false,
        }),
        Err(primary_error) if backup.exists() => {
            if let Ok((envelope, _)) = read_compatible_save(backup, compatibility) {
                fs::copy(backup, path)?;
                return Ok(LoadedSave {
                    envelope: Some(envelope),
                    notice: Some(format!(
                        "Primary save was damaged; restored the backup ({primary_error})."
                    )),
                    needs_rewrite: true,
                    protected: false,
                });
            }
            if save_is_incompatible(backup, compatibility) {
                return Ok(LoadedSave {
                    envelope: None,
                    notice: Some(
                        "The primary save is unreadable and its backup is incompatible. Both files were left in place. Restore matching content or a compatible Storyforge version."
                            .to_owned(),
                    ),
                    needs_rewrite: false,
                    protected: true,
                });
            }
            let archived = archive_save(path);
            let _ = archive_save(backup);
            Ok(LoadedSave {
                envelope: None,
                notice: Some(format!(
                    "Save and backup were unreadable; the primary was moved to {} ({primary_error}).",
                    recovery_location(archived)
                )),
                needs_rewrite: false,
                protected: false,
            })
        }
        Err(error) => {
            let archived = archive_save(path);
            Ok(LoadedSave {
                envelope: None,
                notice: Some(format!(
                    "Save could not be read and was moved to {} ({error}).",
                    recovery_location(archived)
                )),
                needs_rewrite: false,
                protected: false,
            })
        }
    }
}

fn recover_backup(
    path: &Path,
    backup: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Result<Option<LoadedSave>> {
    if !backup.exists() {
        return Ok(None);
    }
    if let Ok((envelope, _)) = read_compatible_save(backup, compatibility) {
        fs::copy(backup, path)?;
        return Ok(Some(LoadedSave {
            envelope: Some(envelope),
            notice: Some("Primary save was missing; restored the backup.".to_owned()),
            needs_rewrite: true,
            protected: false,
        }));
    }
    if save_is_incompatible(backup, compatibility) {
        return Ok(Some(LoadedSave {
            envelope: None,
            notice: Some(
                "The backup is incompatible and was left in place. Restore matching content or a compatible Storyforge version to resume it."
                    .to_owned(),
            ),
            needs_rewrite: false,
            protected: true,
        }));
    }
    let _ = archive_save(backup);
    Ok(None)
}

fn read_compatible_save(
    path: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Result<(SaveEnvelope, bool)> {
    decode_compatible_save(&fs::read_to_string(path)?, compatibility)
}

fn recovery_location(archived: Option<PathBuf>) -> String {
    archived.map_or_else(
        || "recovery storage".to_owned(),
        |path| path.display().to_string(),
    )
}

pub(super) fn preserve_incompatible_save(
    path: &Path,
    backup: &Path,
    compatibility: SaveCompatibility<'_>,
) -> Option<LoadedSave> {
    if !save_is_incompatible(path, compatibility)
        || read_compatible_save(path, compatibility).is_ok()
    {
        return None;
    }

    if backup.exists()
        && let Ok((backup_envelope, _)) = read_compatible_save(backup, compatibility)
    {
        return Some(LoadedSave {
            envelope: Some(backup_envelope),
            notice: Some(
                "The primary save is incompatible and was left in place. A matching backup is available. Preserve the primary before restoring the backup."
                    .to_owned(),
            ),
            needs_rewrite: false,
            protected: true,
        });
    }

    Some(LoadedSave {
        envelope: None,
        notice: Some(
            "The save is incompatible and was left in place. Restore matching content or a compatible Storyforge version to resume it."
                .to_owned(),
        ),
        needs_rewrite: false,
        protected: true,
    })
}

fn save_is_incompatible(path: &Path, compatibility: SaveCompatibility<'_>) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(envelope) = ron::from_str::<SaveEnvelope>(&text) else {
        return false;
    };
    let supported_schema = matches!(
        envelope.schema_version,
        SAVE_SCHEMA_VERSION
            | PREVIOUS_SAVE_SCHEMA_VERSION
            | SCHEMA_NINE_SAVE_SCHEMA_VERSION
            | SCHEMA_EIGHT_SAVE_SCHEMA_VERSION
            | SCHEMA_SEVEN_SAVE_SCHEMA_VERSION
            | SCHEMA_SIX_SAVE_SCHEMA_VERSION
            | SCHEMA_FIVE_SAVE_SCHEMA_VERSION
            | SCHEMA_FOUR_SAVE_SCHEMA_VERSION
            | SCHEMA_THREE_SAVE_SCHEMA_VERSION
            | LEGACY_SAVE_SCHEMA_VERSION
            | LEGACY_VERSIONED_SAVE_SCHEMA_VERSION
    );
    !supported_schema
        || envelope.campaign_id != compatibility.campaign_id
        || (!envelope.ruleset_id.is_empty() && envelope.ruleset_id != compatibility.ruleset_id)
        || (!envelope.ruleset_fingerprint.is_empty()
            && envelope.ruleset_fingerprint != compatibility.ruleset_fingerprint)
        || (!envelope.content_fingerprint.is_empty()
            && envelope.content_fingerprint != compatibility.content_fingerprint)
}

/// Writes a save through a temporary file and retains the previous file as a backup.
pub(super) fn recoverable_write(path: &Path, text: &str) -> io::Result<()> {
    let temporary = temp_path(path);
    let backup = backup_path(path);
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);

    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        fs::rename(path, &backup)?;
    }

    if let Err(error) = fs::rename(&temporary, path) {
        if backup.exists() && !path.exists() {
            let _ = fs::rename(&backup, path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}
