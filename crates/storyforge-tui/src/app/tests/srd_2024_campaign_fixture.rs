use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

fn wizard_campaign() -> storyforge_content::LoadedCampaign {
    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    load_campaign(&pack).expect("the bundled Wizard campaign loads")
}

#[test]
fn paired_echo_choice_loads_the_authored_stable_opponent() {
    let campaign = wizard_campaign();
    let arrival = campaign
        .scenes
        .iter()
        .find(|scene| scene.id.as_str() == "glass.scene.arrival")
        .expect("arrival scene is present");
    assert_eq!(arrival.choices[0].id, "practice");
    assert_eq!(arrival.choices[1].id, "read-chart");
    assert_eq!(arrival.choices[2].id, "practice-pair");
    let setup = arrival
        .choices
        .iter()
        .find(|choice| choice.id == "practice-pair")
        .and_then(|choice| choice.combat.as_ref())
        .expect("paired practice choice starts a duel");

    assert_eq!(setup.encounter_id.as_str(), "glass.encounter.practice-pair");
    assert_eq!(setup.additional_opponents.len(), 1);
    assert_eq!(setup.additional_opponents[0].id.0, 1);
    assert_eq!(setup.additional_opponents[0].position_feet, -30);
    assert_eq!(setup.additional_opponents[0].targeting.distance_feet, 30);
}

#[test]
fn exact_previous_wizard_campaign_save_migrates_and_unknown_fingerprint_is_rejected() {
    let campaign = wizard_campaign();
    let ruleset = &campaign.ruleset;
    let scene = ContentId::new("glass.scene.arrival").expect("valid arrival scene ID");
    let game = GameState::new(scene);
    let mut envelope = save_envelope(
        game,
        "56493c3e4009ac860cf8e68e87a45d93548169567fd1af7b815604375fedcc55",
    );
    envelope.campaign_id.clone_from(&campaign.manifest.id);
    envelope.campaign_version = "0.1.12".into();
    envelope.ruleset_id = ruleset.manifest.id.to_string();
    envelope.ruleset_version = "0.1.43".into();
    envelope.ruleset_fingerprint =
        "094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4".into();
    let previous = super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
        .expect("the published 2024 ruleset has exact migration history")
        .iter()
        .map(
            |(version, fingerprint)| super::super::PreviousSrdFingerprint {
                ruleset_version: version,
                ruleset_fingerprint: fingerprint,
                campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
                    &campaign,
                    fingerprint,
                ),
            },
        )
        .collect::<Vec<_>>();
    let compatibility = SaveCompatibility {
        campaign_id: campaign.manifest.id.as_str(),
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
    assert_eq!(unknown.campaign_version, "0.1.12");

    assert!(super::super::migrate_published_save_if_needed(
        &mut envelope,
        compatibility
    ));
    assert_eq!(envelope.campaign_version, "0.1.28");
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
}

#[test]
fn exact_web_campaign_save_migrates_to_power_word_kill_release() {
    let campaign = wizard_campaign();
    let ruleset = &campaign.ruleset;
    let (version, fingerprint) =
        super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
            .expect("the current SRD has exact predecessor history")
            .last()
            .expect("the latest predecessor is recorded");
    assert_eq!(*version, "0.1.57");
    assert_eq!(
        *fingerprint,
        "6d7df35d6c06b88fe8b17fdca9eb9efac6bd5ea95a92786cf4abbb41b9772bc8"
    );
    let previous_campaign = super::super::previous_srd_campaign_fingerprint(&campaign, fingerprint);
    assert_eq!(
        previous_campaign,
        "97b9bd41466ca5180898a64dd726925ae38cab61ef345931c1552daf0da04964"
    );

    let mut envelope = save_envelope(
        GameState::new(ContentId::new("glass.scene.arrival").expect("valid arrival scene ID")),
        &previous_campaign,
    );
    envelope.campaign_id.clone_from(&campaign.manifest.id);
    envelope.campaign_version = "0.1.27".into();
    envelope.ruleset_id = ruleset.manifest.id.to_string();
    envelope.ruleset_version = (*version).to_owned();
    envelope.ruleset_fingerprint = (*fingerprint).to_owned();
    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: previous_campaign,
    }];
    let compatibility = SaveCompatibility {
        campaign_id: campaign.manifest.id.as_str(),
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
    assert_eq!(envelope.campaign_version, "0.1.28");
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
    assert_eq!(envelope.ruleset_version, "0.1.58");
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
}

#[test]
fn standalone_2024_ruleset_tracks_foresight_predecessor() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
    let ruleset = storyforge_content::load_ruleset(&path).expect("standalone SRD loads");

    assert_eq!(ruleset.manifest.version, "0.1.62");
    assert_eq!(
        ruleset.fingerprint,
        "b8ba0ceeb9df805209ca01e34b13ea76fb49bef76433266b2c04a096e540ca42"
    );
    let predecessor =
        super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), &ruleset)
            .expect("standalone history is registered")
            .last()
            .copied()
            .expect("latest predecessor is present");
    assert_eq!(
        predecessor,
        (
            "0.1.61",
            "5ee00e24fc37e82c4f05e762db04b01016e87b64ca99e7313263b44b03dfc053"
        )
    );
}
