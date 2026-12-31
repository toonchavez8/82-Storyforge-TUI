//! Exact predecessor migration coverage for multi-opponent area spell text.

use super::super::{
    is_compatible_academy_release, is_compatible_wands_wizards_patch,
    migrate_published_save_if_needed,
};
use super::{ContentId, GameState, Path, SaveCompatibility, load_campaign, save_envelope};

const PREVIOUS_ACADEMY_RULESET_FINGERPRINT: &str =
    "a4ea81b238439f256d5370229932dcc5c9d352ce1c9b160d2f0925f98c8ea522";
const PREVIOUS_ACADEMY_CAMPAIGN_FINGERPRINT: &str =
    "405e6a22b005abc2d1a43078d2f2b5d4a865a08c201bcb61d22b39620bc3bf6a";
const HISTORIC_ACADEMY_RULESET_FINGERPRINT: &str =
    "9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba";
const HISTORIC_ACADEMY_CAMPAIGN_FINGERPRINT: &str =
    "96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16";
const PREVIOUS_STANDALONE_RULESET_FINGERPRINT: &str =
    "42278115e32fa2d96126da0287dfd83a47d971d09c9a68448487eba7c0b276c0";

#[test]
fn exact_academy_predecessor_migrates_to_multi_opponent_area_spells() {
    let campaign_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
    let campaign = load_campaign(&campaign_path).expect("the current Academy pack loads");
    let ruleset = &campaign.ruleset;
    assert_eq!(campaign.manifest.version, "0.1.229");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.245");

    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        PREVIOUS_ACADEMY_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.campaign_version = "0.1.228".to_owned();
    previous.ruleset_id = "storyforge.wands-wizards".to_owned();
    previous.ruleset_version = "1.4-storyforge.244".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_ACADEMY_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.244",
        "1.4-storyforge.245"
    ));
    let mut altered_ruleset = previous.clone();
    altered_ruleset.ruleset_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered_ruleset,
        "1.4-storyforge.244",
        "1.4-storyforge.245"
    ));
    let mut altered_campaign = previous.clone();
    altered_campaign.content_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &altered_campaign,
        "1.4-storyforge.244",
        "1.4-storyforge.245"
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
    assert_eq!(previous.campaign_version, "0.1.229");
    assert_eq!(previous.ruleset_version, "1.4-storyforge.245");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
    assert_eq!(previous.content_fingerprint, campaign.fingerprint);
}

#[test]
fn earlier_academy_fingerprint_chain_still_reaches_the_current_release() {
    let mut previous = save_envelope(
        GameState::new(ContentId::new("academy.scene.arrival").unwrap()),
        HISTORIC_ACADEMY_CAMPAIGN_FINGERPRINT,
    );
    previous.campaign_id = "academy-demo".to_owned();
    previous.ruleset_version = "1.4-storyforge.243".to_owned();
    previous.ruleset_fingerprint = HISTORIC_ACADEMY_RULESET_FINGERPRINT.to_owned();

    assert!(is_compatible_academy_release(
        &previous,
        "1.4-storyforge.243",
        "1.4-storyforge.245"
    ));
    previous.content_fingerprint.push('0');
    assert!(!is_compatible_academy_release(
        &previous,
        "1.4-storyforge.243",
        "1.4-storyforge.245"
    ));
}

#[test]
fn standalone_wands_wizards_spell_patch_migrates_from_the_exact_prior_version() {
    let ruleset_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
    let ruleset = storyforge_content::load_ruleset(&ruleset_path)
        .expect("the standalone Wands & Wizards ruleset loads");
    assert_eq!(ruleset.manifest.version, "1.4-storyforge.230");
    assert_ne!(ruleset.fingerprint, PREVIOUS_STANDALONE_RULESET_FINGERPRINT);
    assert!(is_compatible_wands_wizards_patch(
        "custom-campaign",
        ruleset.manifest.id.as_str(),
        "1.4-storyforge.229",
        "1.4-storyforge.230"
    ));

    let mut previous = save_envelope(
        GameState::new(ContentId::new("custom.scene.arrival").unwrap()),
        "custom-campaign-before-area-opponent-support",
    );
    previous.campaign_id = "custom-campaign".to_owned();
    previous.ruleset_id = ruleset.manifest.id.to_string();
    previous.ruleset_version = "1.4-storyforge.229".to_owned();
    previous.ruleset_fingerprint = PREVIOUS_STANDALONE_RULESET_FINGERPRINT.to_owned();

    let compatibility = SaveCompatibility {
        campaign_id: "custom-campaign",
        content_fingerprint: "custom-campaign-with-wands-wizards-1.4.230",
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
    assert_eq!(previous.ruleset_version, "1.4-storyforge.230");
    assert_eq!(previous.ruleset_fingerprint, ruleset.fingerprint);
}
