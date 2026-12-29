use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

#[test]
fn previous_2024_nick_release_preserves_saves_and_rejects_unknown_packs() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let campaign = load_campaign(&pack).unwrap();
    let ruleset = &campaign.ruleset;
    let predecessors =
        super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset).unwrap();
    let (version, fingerprint) = predecessors
        .iter()
        .find(|(version, _)| *version == "0.1.44")
        .unwrap();
    assert_eq!(*version, "0.1.44");
    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
            &campaign,
            fingerprint,
        ),
    }];
    assert_eq!(
        previous[0].campaign_fingerprint,
        "cb73a30ad58a65250d3a784c923f2525e5b8f0bdea1e533a1b74fd64f04e4d0d"
    );
    let mut game = GameState::new(ContentId::new("glass.scene.arrival").unwrap());
    game.character = Some(storyforge_core::CharacterAggregate::new(
        ruleset.manifest.id.clone(),
        (*fingerprint).to_owned(),
    ));
    let mut envelope = save_envelope(game.clone(), &previous[0].campaign_fingerprint);
    envelope.campaign_id = campaign.manifest.id.clone();
    envelope.campaign_version = "0.1.14".into();
    envelope.ruleset_id = ruleset.manifest.id.to_string();
    envelope.ruleset_version = (*version).into();
    envelope.ruleset_fingerprint = (*fingerprint).into();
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
    assert_eq!(envelope.campaign_version, "0.1.21");
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
    assert_eq!(envelope.payload.game.active_scene, game.active_scene);
    assert_eq!(
        envelope.payload.game.character.unwrap().ruleset_fingerprint,
        ruleset.fingerprint
    );
}
