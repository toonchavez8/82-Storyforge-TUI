use super::super::{
    is_compatible_academy_release, is_compatible_wands_wizards_patch,
    migrate_published_save_if_needed,
};
use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

const PREVIOUS_RULESET_FINGERPRINT: &str =
    "ff4c411c86f1c130e73552341377c58b5fa72afb5b84c7fdb91b93ac5f68cc86";
const PREVIOUS_CAMPAIGN_FINGERPRINT: &str =
    "dd4637dab1547f24ef62b18da0f3da3ec79d8daf3836076e337c91ee3375732f";

#[test]
fn exact_draught_indifference_predecessor_migrates_and_altered_fingerprints_fail() {
    assert!(is_compatible_wands_wizards_patch(
        "custom-campaign",
        "storyforge.wands-wizards",
        "1.4-storyforge.227",
        "1.4-storyforge.228"
    ));
    assert!(!is_compatible_wands_wizards_patch(
        "academy-demo",
        "storyforge.wands-wizards",
        "1.4-storyforge.227",
        "1.4-storyforge.228"
    ));

    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.campaign_version = "0.1.226".to_owned();
    previous.ruleset_id = "storyforge.wands-wizards".to_owned();
    previous.ruleset_version = "1.4-storyforge.242".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.242",
        "1.4-storyforge.243"
    ));

    let campaign_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = load_campaign(&campaign_path).expect("current Academy pack should load");
    let ruleset = &campaign.ruleset;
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

    previous.ruleset_version = "1.4-storyforge.242".to_owned();
    previous.ruleset_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &previous,
        "1.4-storyforge.242",
        "1.4-storyforge.243"
    ));
}
