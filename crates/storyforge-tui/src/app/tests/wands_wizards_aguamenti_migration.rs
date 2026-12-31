//! Save compatibility for the W&W Aguamenti rules release.

use super::super::{
    is_compatible_academy_release, is_compatible_wands_wizards_patch,
    migrate_published_save_if_needed,
};
use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

const PREVIOUS_ACADEMY_RULESET_FINGERPRINT: &str =
    "4e2136767be383a4deacd54f17899121ea43594e9ec640cc99aead529c08d82b";
const PREVIOUS_ACADEMY_CAMPAIGN_FINGERPRINT: &str =
    "890cf782d70ecea89ae53bf6f6618120082b371d1691be652b20526bdbaf2303";

#[test]
fn exact_academy_predecessor_migrates_to_aguamenti() {
    let campaign_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = load_campaign(&campaign_path).expect("the current Academy pack loads");
    let ruleset = &campaign.ruleset;
    assert_eq!(campaign.manifest.version, "0.1.231");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.247");

    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_ACADEMY_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.campaign_version = "0.1.230".to_owned();
    previous.ruleset_id = "storyforge.wands-wizards".to_owned();
    previous.ruleset_version = "1.4-storyforge.246".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_ACADEMY_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.246",
        "1.4-storyforge.247"
    ));
    let mut altered = previous.clone();
    altered.content_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered,
        "1.4-storyforge.246",
        "1.4-storyforge.247"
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
    assert_eq!(previous.campaign_version, "0.1.231");
    assert_eq!(previous.ruleset_version, "1.4-storyforge.247");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(previous.content_fingerprint, campaign.fingerprint);
}

#[test]
fn standalone_wands_wizards_aguamenti_patch_migrates_from_the_prior_version() {
    let ruleset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
    let ruleset = storyforge_content::load_ruleset(&ruleset_path)
        .expect("the standalone Wands & Wizards ruleset loads");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.232");
    assert!(is_compatible_wands_wizards_patch(
        "custom-campaign",
        ruleset.manifest.id.as_str(),
        "1.4-storyforge.231",
        "1.4-storyforge.232"
    ));

    let mut previous = save_envelope(
        GameState::new(ContentId::new("custom.scene.arrival").unwrap()),
        "custom-campaign-before-aguamenti",
    );
    previous.campaign_id = "custom-campaign".to_owned();
    previous.ruleset_id = ruleset.manifest.id.to_string();
    previous.ruleset_version = "1.4-storyforge.231".to_owned();
    previous.ruleset_fingerprint = "previous-standalone-wands-wizards".to_owned();

    let compatibility = SaveCompatibility {
        campaign_id: "custom-campaign",
        content_fingerprint: "custom-campaign-with-wands-wizards-1.4.232",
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
    assert_eq!(previous.ruleset_version, "1.4-storyforge.232");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
}
