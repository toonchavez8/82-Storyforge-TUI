//! Decodes versioned saves and coordinates compatible migrations.

use super::{
    ContentId, LEGACY_SAVE_SCHEMA_VERSION, LEGACY_VERSIONED_SAVE_SCHEMA_VERSION, LegacySaveFile,
    PREVIOUS_SAVE_SCHEMA_VERSION, Result, SAVE_SCHEMA_VERSION, SCHEMA_EIGHT_SAVE_SCHEMA_VERSION,
    SCHEMA_ELEVEN_SAVE_SCHEMA_VERSION, SCHEMA_FIVE_SAVE_SCHEMA_VERSION,
    SCHEMA_FOUR_SAVE_SCHEMA_VERSION, SCHEMA_NINE_SAVE_SCHEMA_VERSION,
    SCHEMA_SEVEN_SAVE_SCHEMA_VERSION, SCHEMA_SIX_SAVE_SCHEMA_VERSION,
    SCHEMA_THREE_SAVE_SCHEMA_VERSION, SaveCompatibility, SaveEnvelope, SavePayload, SaveSlot,
    backfill_signature_spell_resources, migrate_published_save_if_needed,
};

pub(super) fn update_save_ruleset_origin(
    envelope: &mut SaveEnvelope,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
    content_fingerprint: &str,
) {
    if let Some(character) = envelope.payload.game.character.as_mut() {
        if let Ok(id) = ContentId::new(ruleset_id) {
            id.clone_into(&mut character.ruleset_id);
        }
        ruleset_fingerprint.clone_into(&mut character.ruleset_fingerprint);
    }
    ruleset_version.clone_into(&mut envelope.ruleset_version);
    ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
    content_fingerprint.clone_into(&mut envelope.content_fingerprint);
}

#[cfg(test)]
pub(super) fn decode_save(
    text: &str,
    campaign_id: &str,
    content_fingerprint: &str,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
) -> Result<(SaveEnvelope, bool)> {
    decode_compatible_save(
        text,
        SaveCompatibility {
            campaign_id,
            content_fingerprint,
            ruleset_id,
            ruleset_version,
            ruleset_fingerprint,
            previous_srd_fingerprints: None,
            ruleset_catalog: None,
        },
    )
}

pub(super) fn decode_compatible_save(
    text: &str,
    compatibility: SaveCompatibility<'_>,
) -> Result<(SaveEnvelope, bool)> {
    let SaveCompatibility {
        campaign_id,
        content_fingerprint,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
        ..
    } = compatibility;
    if let Ok(mut envelope) = ron::from_str::<SaveEnvelope>(text) {
        if !matches!(
            envelope.schema_version,
            SAVE_SCHEMA_VERSION
                | PREVIOUS_SAVE_SCHEMA_VERSION
                | SCHEMA_ELEVEN_SAVE_SCHEMA_VERSION
                | SCHEMA_NINE_SAVE_SCHEMA_VERSION
                | SCHEMA_EIGHT_SAVE_SCHEMA_VERSION
                | SCHEMA_SEVEN_SAVE_SCHEMA_VERSION
                | SCHEMA_SIX_SAVE_SCHEMA_VERSION
                | SCHEMA_FIVE_SAVE_SCHEMA_VERSION
                | SCHEMA_FOUR_SAVE_SCHEMA_VERSION
                | SCHEMA_THREE_SAVE_SCHEMA_VERSION
                | LEGACY_SAVE_SCHEMA_VERSION
                | LEGACY_VERSIONED_SAVE_SCHEMA_VERSION
        ) {
            return Err(color_eyre::eyre::eyre!(
                "unsupported save schema {}",
                envelope.schema_version
            ));
        }
        if envelope.campaign_id != campaign_id {
            return Err(color_eyre::eyre::eyre!(
                "save belongs to campaign `{}`",
                envelope.campaign_id
            ));
        }
        if envelope.schema_version == LEGACY_VERSIONED_SAVE_SCHEMA_VERSION {
            envelope.schema_version = SAVE_SCHEMA_VERSION;
            ruleset_id.clone_into(&mut envelope.ruleset_id);
            ruleset_version.clone_into(&mut envelope.ruleset_version);
            ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
            content_fingerprint.clone_into(&mut envelope.content_fingerprint);
            return Ok((envelope, true));
        }
        let mut migrated = envelope.schema_version < SAVE_SCHEMA_VERSION;
        if migrated {
            // Older schemas default inventory, attunement, currency, shops,
            // loot claims, and known recipes. Rest events without recovery
            // snapshots keep their earlier HP-only behavior. Preserve matching
            // fingerprints.
            envelope.schema_version = SAVE_SCHEMA_VERSION;
        }
        if envelope.ruleset_id.is_empty() {
            ruleset_id.clone_into(&mut envelope.ruleset_id);
            migrated = true;
        }
        if envelope.ruleset_version.is_empty() {
            ruleset_version.clone_into(&mut envelope.ruleset_version);
            migrated = true;
        }
        if envelope.ruleset_fingerprint.is_empty() {
            ruleset_fingerprint.clone_into(&mut envelope.ruleset_fingerprint);
            migrated = true;
        }
        if envelope.ruleset_id != ruleset_id {
            return Err(color_eyre::eyre::eyre!(
                "save belongs to ruleset `{}`",
                envelope.ruleset_id
            ));
        }
        migrated |= migrate_published_save_if_needed(&mut envelope, compatibility);
        if envelope.ruleset_fingerprint != ruleset_fingerprint {
            return Err(color_eyre::eyre::eyre!(
                "save ruleset fingerprint does not match the loaded ruleset"
            ));
        }
        if envelope.content_fingerprint.is_empty() {
            content_fingerprint.clone_into(&mut envelope.content_fingerprint);
            migrated = true;
        }
        if envelope.content_fingerprint != content_fingerprint {
            return Err(color_eyre::eyre::eyre!(
                "save content fingerprint does not match the loaded campaign"
            ));
        }
        if migrated
            && backfill_signature_spell_resources(&mut envelope.payload.game)
            && let Some(character) = envelope.payload.game.character.as_mut()
        {
            ruleset_fingerprint.clone_into(&mut character.ruleset_fingerprint);
        }
        return Ok((envelope, migrated));
    }

    decode_unversioned_legacy_save(
        text,
        campaign_id,
        content_fingerprint,
        ruleset_id,
        ruleset_version,
        ruleset_fingerprint,
    )
}

pub(super) fn decode_unversioned_legacy_save(
    text: &str,
    campaign_id: &str,
    content_fingerprint: &str,
    ruleset_id: &str,
    ruleset_version: &str,
    ruleset_fingerprint: &str,
) -> Result<(SaveEnvelope, bool)> {
    let legacy = ron::from_str::<LegacySaveFile>(text)?;
    Ok((
        SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            campaign_id: campaign_id.to_owned(),
            campaign_version: String::new(),
            campaign_schema_version: None,
            ruleset_id: ruleset_id.to_owned(),
            ruleset_version: ruleset_version.to_owned(),
            ruleset_fingerprint: ruleset_fingerprint.to_owned(),
            slot: SaveSlot::Autosave,
            content_fingerprint: content_fingerprint.to_owned(),
            mods: Vec::new(),
            payload: SavePayload {
                creation: legacy.creation,
                game: legacy.game,
                creation_log: legacy.creation_log,
                dice_log: legacy.dice_log,
            },
        },
        true,
    ))
}
