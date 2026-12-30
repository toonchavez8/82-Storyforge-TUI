//! Exact predecessor migration coverage for the Academy Protego Totalum release.

use super::super::{
    is_compatible_academy_release, is_compatible_wands_wizards_patch,
    migrate_published_save_if_needed,
};
use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

const PREVIOUS_RULESET_FINGERPRINT: &str =
    "9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba";
const PREVIOUS_CAMPAIGN_FINGERPRINT: &str =
    "96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16";
const PREVIOUS_STANDALONE_RULESET_FINGERPRINT: &str =
    "630fab6cbfb332e53f279247fa0aa3f0d10ca892589a6ad2773ed40fda9cf8ff";
const CURRENT_STANDALONE_RULESET_FINGERPRINT: &str =
    "42278115e32fa2d96126da0287dfd83a47d971d09c9a68448487eba7c0b276c0";

#[test]
fn exact_academy_predecessor_migrates_to_protego_totalum_and_altered_fingerprints_fail() {
    let campaign_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = load_campaign(&campaign_path).expect("the current Academy pack loads");
    let ruleset = &campaign.ruleset;
    assert_eq!(campaign.manifest.version, "0.1.228");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.244");

    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.campaign_version = "0.1.227".to_owned();
    previous.ruleset_id = "storyforge.wands-wizards".to_owned();
    previous.ruleset_version = "1.4-storyforge.243".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.243",
        "1.4-storyforge.244"
    ));
    let mut altered = previous.clone();
    altered.content_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered,
        "1.4-storyforge.243",
        "1.4-storyforge.244"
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
    assert_eq!(previous.campaign_version, "0.1.228");
    assert_eq!(previous.ruleset_version, "1.4-storyforge.244");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(previous.content_fingerprint, campaign.fingerprint);
}

#[test]
fn standalone_wands_wizards_patch_preserves_the_exact_pack_release_identity() {
    let ruleset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
    let ruleset = storyforge_content::load_ruleset(&ruleset_path)
        .expect("the standalone Wands & Wizards ruleset loads");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.229");
    assert_eq!(ruleset.fingerprint, CURRENT_STANDALONE_RULESET_FINGERPRINT);
    assert!(is_compatible_wands_wizards_patch(
        "custom-campaign",
        ruleset.manifest.id.as_str(),
        "1.4-storyforge.228",
        "1.4-storyforge.229"
    ));

    let mut previous = save_envelope(
        GameState::new(ContentId::new("custom.scene.arrival").unwrap()),
        "custom-campaign-before-protego-totalum",
    );
    previous.campaign_id = "custom-campaign".to_owned();
    previous.ruleset_id = ruleset.manifest.id.to_string();
    previous.ruleset_version = "1.4-storyforge.228".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_STANDALONE_RULESET_FINGERPRINT.to_owned();

    let compatibility = SaveCompatibility {
        campaign_id: "custom-campaign",
        content_fingerprint: "custom-campaign-with-wands-wizards-1.4.229",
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
    assert_eq!(previous.ruleset_version, "1.4-storyforge.229");
    assert_eq!(
        previous.ruleset_fingerprint,
        CURRENT_STANDALONE_RULESET_FINGERPRINT
    );
}
