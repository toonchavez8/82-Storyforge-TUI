use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

#[test]
fn exact_srd_2024_predecessor_saves_migrate_to_tactical_shift_ruleset() {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-fighter");
    let campaign = load_campaign(&pack).expect("the Fighter campaign should load");
    let ruleset = &campaign.ruleset;
    let predecessors =
        super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
            .expect("the published SRD ruleset should expose its exact predecessors");
    let (version, fingerprint) = predecessors.last().unwrap();
    assert_eq!(*version, "0.1.47");
    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
            &campaign,
            fingerprint,
        ),
    }];

    let mut game = GameState::new(ContentId::new("glass.scene.arrival").unwrap());
    game.character = Some(storyforge_core::CharacterAggregate::new(
        ruleset.manifest.id.clone(),
        (*fingerprint).to_owned(),
    ));
    let mut envelope = save_envelope(game.clone(), &previous[0].campaign_fingerprint);
    envelope.campaign_id = campaign.manifest.id.clone();
    envelope.campaign_version = "0.1.0".to_owned();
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
    assert!(super::super::migrate_published_save_if_needed(
        &mut envelope,
        compatibility
    ));
    assert_eq!(envelope.ruleset_version, "0.1.48");
    assert_eq!(envelope.campaign_version, "0.1.1");
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
    assert_eq!(
        envelope.payload.game.character.unwrap().ruleset_fingerprint,
        ruleset.fingerprint
    );
    assert_eq!(envelope.payload.game.active_scene, game.active_scene);
}

#[test]
fn tactical_mind_key_reports_why_it_is_unavailable_without_a_failed_check() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let key = crate::action::UiAction::from(KeyEvent::new(KeyCode::Char('T'), KeyModifiers::NONE));
    assert_eq!(key, crate::action::UiAction::UseTacticalMind);

    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/arc-demo");
    let mut app = super::super::App::load_pack(&pack).unwrap();
    app.update(key);
    assert!(
        app.creation_message
            .as_deref()
            .is_some_and(|message| message.contains("failed active check"))
    );
}
