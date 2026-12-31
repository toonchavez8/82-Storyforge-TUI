use super::super::{is_compatible_academy_release, migrate_published_save_if_needed};
use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

const PREVIOUS_RULESET_FINGERPRINT: &str =
    "8db5fe6988f45d368a262ebf20da1e9e3878781bbe9687a8b9eacbbc18741868";
const PREVIOUS_CAMPAIGN_FINGERPRINT: &str =
    "44f0acb4e6490a90238d9fad2ae10557ee5879a7d556a681bd734c0dc602536c";

#[test]
fn exact_draught_predecessor_is_accepted_and_altered_fingerprints_are_rejected() {
    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.campaign_version = "0.1.225".to_owned();
    previous.ruleset_id = "storyforge.wands-wizards".to_owned();
    previous.ruleset_version = "1.4-storyforge.241".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.241",
        "1.4-storyforge.242"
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
    assert_eq!(previous.campaign_version, "0.1.229");
    assert_eq!(previous.ruleset_version, "1.4-storyforge.245");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(previous.content_fingerprint, campaign.fingerprint);
    assert!(previous.payload.game.condition_suppressions.is_empty());

    let mut altered = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_CAMPAIGN_FINGERPRINT,
    );
    altered.campaign_id = "academy-demo".to_owned();
    altered.campaign_version = "0.1.225".to_owned();
    altered.ruleset_id = "storyforge.wands-wizards".to_owned();
    altered.ruleset_version = "1.4-storyforge.241".to_owned();
    altered.ruleset_fingerprint = PREVIOUS_RULESET_FINGERPRINT.to_owned();
    altered.content_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered,
        "1.4-storyforge.241",
        "1.4-storyforge.242"
    ));

    altered.content_fingerprint = PREVIOUS_CAMPAIGN_FINGERPRINT.to_owned();
    altered.ruleset_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered,
        "1.4-storyforge.241",
        "1.4-storyforge.242"
    ));
}
