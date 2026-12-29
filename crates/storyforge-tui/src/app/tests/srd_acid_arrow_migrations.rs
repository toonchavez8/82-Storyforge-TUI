//! Exact predecessor migrations for the Acid Arrow SRD releases.

use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};
use storyforge_core::CharacterAggregate;

#[test]
fn latest_2014_wizard_save_migrates_from_its_exact_embedded_ruleset() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard");
    let campaign = load_campaign(&root).expect("the 2014 Wizard campaign loads");
    let ruleset = &campaign.ruleset;
    let history = super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
        .expect("the published 2014 ruleset has migration history");
    let (version, fingerprint) = history
        .last()
        .expect("the exact preceding 2014 ruleset release is registered");
    assert_eq!(*version, "0.1.41");
    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
            &campaign,
            fingerprint,
        ),
    }];

    let mut envelope = save_envelope(
        GameState::new(ContentId::new("observatory.scene.arrival").unwrap()),
        &previous[0].campaign_fingerprint,
    );
    envelope.campaign_id.clone_from(&campaign.manifest.id);
    envelope.campaign_version = "0.1.2".to_owned();
    envelope.ruleset_id = ruleset.manifest.id.to_string();
    envelope.ruleset_version = (*version).to_owned();
    envelope.ruleset_fingerprint = (*fingerprint).to_owned();
    envelope.payload.game.character = Some(CharacterAggregate::new(
        ruleset.manifest.id.clone(),
        (*fingerprint).to_owned(),
    ));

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
    assert_eq!(envelope.campaign_version, "0.1.3");
    assert_eq!(envelope.ruleset_version, "0.1.42");
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
    assert_eq!(
        envelope.payload.game.character.unwrap().ruleset_fingerprint,
        ruleset.fingerprint
    );
}

#[test]
fn latest_2024_wizard_save_migrates_from_its_exact_embedded_ruleset() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard");
    let campaign = load_campaign(&root).expect("the 2024 Wizard campaign loads");
    let ruleset = &campaign.ruleset;
    let history = super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), ruleset)
        .expect("the published 2024 Wizard ruleset has migration history");
    let (version, fingerprint) = history
        .iter()
        .find(|(version, _)| *version == "0.1.45")
        .expect("the exact preceding embedded Wizard ruleset release is registered");
    let previous = [super::super::PreviousSrdFingerprint {
        ruleset_version: version,
        ruleset_fingerprint: fingerprint,
        campaign_fingerprint: super::super::previous_srd_campaign_fingerprint(
            &campaign,
            fingerprint,
        ),
    }];

    let mut envelope = save_envelope(
        GameState::new(ContentId::new("glass.scene.arrival").unwrap()),
        &previous[0].campaign_fingerprint,
    );
    envelope.campaign_id.clone_from(&campaign.manifest.id);
    envelope.campaign_version = "0.1.15".to_owned();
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
    assert_eq!(envelope.campaign_version, "0.1.16");
    assert_eq!(envelope.ruleset_version, "0.1.46");
    assert_eq!(envelope.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(envelope.content_fingerprint, campaign.fingerprint);
}

#[test]
fn standalone_srd_rulesets_register_the_exact_acid_arrow_predecessors() {
    for (pack, version, current_fingerprint, predecessor_version, predecessor_fingerprint) in [
        (
            "dnd-5e-2014-srd",
            "0.1.42",
            "6471396b11427f9ace60aa7932d81dd71837f772303519d7228c3ab70bf5ef97",
            "0.1.41",
            "87cb8b95f031e4b4ca955e33046d03e3de16edae600b7d8720bd9dcf80a3574d",
        ),
        (
            "dnd-5e-2024-srd",
            "0.1.50",
            "1c763acba356b1dee9efd8d3cabd32f8aab500da52c001dfe754d2c69db69ea6",
            "0.1.49",
            "922b0bf89555ebe305359c71afa91b4c96e230a50b38504e21bd7c3eb3c812e3",
        ),
    ] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../rulesets/{pack}"));
        let ruleset =
            storyforge_content::load_ruleset(&root).expect("the standalone SRD ruleset loads");
        assert_eq!(ruleset.manifest.version, version);
        assert_eq!(ruleset.fingerprint, current_fingerprint);

        let history =
            super::super::previous_srd_fingerprints(ruleset.manifest.id.as_str(), &ruleset)
                .expect("the current standalone SRD ruleset has exact migration history");
        assert_eq!(
            history.last(),
            Some(&(predecessor_version, predecessor_fingerprint))
        );
    }
}
