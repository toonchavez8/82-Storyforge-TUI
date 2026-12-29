//! Exact published 2014 ruleset migration coverage for Protection content.

use super::{
    ContentId, GameState, Path, SaveCompatibility, SaveEnvelope, load_campaign, save_envelope,
};
use storyforge_core::CharacterAggregate;

#[test]
fn previous_2014_protection_release_migrates_exact_saves() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard");
    let campaign = load_campaign(&pack).expect("the 2014 Wizard campaign should load");
    let ruleset = &campaign.ruleset;
    let predecessors =
        super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
            .expect("the published 2014 ruleset should have migration history");
    let (version, fingerprint) = predecessors
        .last()
        .expect("the .39 release should be listed");
    assert_eq!(*version, "0.1.40");

    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
            &campaign,
            fingerprint,
        ),
    }];
    let mut game = GameState::new(ContentId::new("observatory.scene.arrival").unwrap());
    game.character = Some(CharacterAggregate::new(
        ruleset.manifest.id.clone(),
        (*fingerprint).to_owned(),
    ));
    let mut envelope = save_envelope(game.clone(), &previous[0].campaign_fingerprint);
    envelope.campaign_id = campaign.manifest.id.clone();
    envelope.campaign_version = campaign.manifest.version.clone();
    envelope.ruleset_id = ruleset.manifest.id.to_string();
    envelope.ruleset_version = (*version).to_owned();
    envelope.ruleset_fingerprint = (*fingerprint).to_owned();

    let compatibility = SaveCompatibility {
        campaign_id: &campaign.manifest.id,
        content_fingerprint: &campaign.fingerprint,
        ruleset_id: ruleset.manifest.id.as_str(),
        ruleset_version: &ruleset.manifest.version,
        ruleset_fingerprint: &ruleset.fingerprint,
        previous_srd_fingerprints: Some(&previous),
        ruleset_catalog: Some(&ruleset.catalog),
    };
    let mut unknown = envelope.clone();
    unknown.content_fingerprint.push('0');
    assert!(!super::super::migrate_published_save_if_needed(
        &mut unknown,
        compatibility
    ));
    assert!(super::super::migrate_published_save_if_needed(
        &mut envelope,
        compatibility
    ));
    assert_eq!(envelope.ruleset_version, "0.1.41");
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
    assert_eq!(envelope.payload.game.active_scene, game.active_scene);
    assert_eq!(
        envelope.payload.game.character.unwrap().ruleset_fingerprint,
        ruleset.fingerprint
    );
}

#[test]
fn historical_2014_playtest_save_migrates_from_its_exact_fixture_fingerprint() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard");
    let campaign = load_campaign(&pack).expect("the 2014 Wizard campaign should load");
    let ruleset = &campaign.ruleset;
    let mut envelope: SaveEnvelope = ron::from_str(include_str!(
        "../../../../../scripts/fixtures/srd2014-wizard-ice-storm.ron"
    ))
    .expect("the committed Ice Storm playtest save should decode");
    assert_eq!(envelope.ruleset_version, "0.1.23");

    let history = super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
        .expect("the published 2014 ruleset should have migration history");
    let (version, fingerprint) = history
        .iter()
        .find(|(version, _)| *version == "0.1.23")
        .expect("the exact Ice Storm ruleset release should be listed");
    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
            &campaign,
            fingerprint,
        ),
    }];
    let compatibility = SaveCompatibility {
        campaign_id: &campaign.manifest.id,
        content_fingerprint: &campaign.fingerprint,
        ruleset_id: ruleset.manifest.id.as_str(),
        ruleset_version: &ruleset.manifest.version,
        ruleset_fingerprint: &ruleset.fingerprint,
        previous_srd_fingerprints: Some(&previous),
        ruleset_catalog: Some(&ruleset.catalog),
    };

    let mut unknown = envelope.clone();
    unknown.content_fingerprint.push('0');
    assert!(!super::super::migrate_published_save_if_needed(
        &mut unknown,
        compatibility
    ));
    assert!(super::super::migrate_published_save_if_needed(
        &mut envelope,
        compatibility
    ));
    assert_eq!(envelope.campaign_version, "0.1.2");
    assert_eq!(envelope.ruleset_version, "0.1.41");
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
}
