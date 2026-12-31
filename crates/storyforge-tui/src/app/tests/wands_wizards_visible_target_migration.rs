//! Save compatibility for the W&W visible-opponent target policy patch.

use super::super::{
    is_compatible_academy_release, is_compatible_wands_wizards_patch,
    migrate_published_save_if_needed,
};
use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

const PREVIOUS_ACADEMY_RULESET_FINGERPRINT: &str =
    "44b12a8e0068db43368dff816b979a39c4fc7736a055822d58ab231fe80cdf35";
const PREVIOUS_ACADEMY_CAMPAIGN_FINGERPRINT: &str =
    "aa8a45b3973b587e4ba8fb13bd3b973641ad82f0f2246c4063985c97c6dbf376";

#[test]
fn exact_academy_predecessor_migrates_to_visible_opponent_targeting() {
    let campaign_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = load_campaign(&campaign_path).expect("the current Academy pack loads");
    let ruleset = &campaign.ruleset;
    assert_eq!(campaign.manifest.version, "0.1.230");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.246");

    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_ACADEMY_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.campaign_version = "0.1.229".to_owned();
    previous.ruleset_id = "storyforge.wands-wizards".to_owned();
    previous.ruleset_version = "1.4-storyforge.245".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_ACADEMY_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.245",
        "1.4-storyforge.246"
    ));
    let mut altered = previous.clone();
    altered.content_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered,
        "1.4-storyforge.245",
        "1.4-storyforge.246"
    ));

    let compatibility = SaveCompatibility {
        campaign_id: campaign.manifest.id.as_str(),
        content_fingerprint: &campaign.fingerprint,
        ruleset_id: ruleset.manifest.id.as_str(),
        ruleset_version: &ruleset.manifest.version,
        ruleset_fingerprint: &ruleset.fingerprint,
        previous_srd_fingerprints: None,
        ruleset_catalog: Some(&ruleset.catalog),
    };
    assert!(migrate_published_save_if_needed(
        &mut previous,
        compatibility
    ));
    assert_eq!(previous.campaign_version, "0.1.230");
    assert_eq!(previous.ruleset_version, "1.4-storyforge.246");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(previous.content_fingerprint, campaign.fingerprint);
}

#[test]
fn standalone_wands_wizards_visible_target_patch_migrates_from_the_prior_version() {
    let ruleset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
    let ruleset = storyforge_content::load_ruleset(&ruleset_path)
        .expect("the standalone Wands & Wizards ruleset loads");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.231");
    assert!(is_compatible_wands_wizards_patch(
        "custom-campaign",
        ruleset.manifest.id.as_str(),
        "1.4-storyforge.230",
        "1.4-storyforge.231"
    ));

    let mut previous = save_envelope(
        GameState::new(ContentId::new("custom.scene.arrival").unwrap()),
        "custom-campaign-before-visible-target-policy",
    );
    previous.campaign_id = "custom-campaign".to_owned();
    previous.ruleset_id = ruleset.manifest.id.to_string();
    previous.ruleset_version = "1.4-storyforge.230".to_owned();
    previous.ruleset_fingerprint = "previous-standalone-wands-wizards".to_owned();

    let compatibility = SaveCompatibility {
        campaign_id: "custom-campaign",
        content_fingerprint: "custom-campaign-with-wands-wizards-1.4.231",
        ruleset_id: ruleset.manifest.id.as_str(),
        ruleset_version: &ruleset.manifest.version,
        ruleset_fingerprint: &ruleset.fingerprint,
        previous_srd_fingerprints: None,
        ruleset_catalog: Some(&ruleset.catalog),
    };
    assert!(migrate_published_save_if_needed(
        &mut previous,
        compatibility
    ));
    assert_eq!(previous.ruleset_version, "1.4-storyforge.231");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
}
