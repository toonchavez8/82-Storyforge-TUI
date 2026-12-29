//! Exact fingerprint gate for the Academy release that adds timed suppression.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version != "1.4-storyforge.242" {
        return false;
    }
    if previous_version == "1.4-storyforge.241" {
        return envelope.ruleset_fingerprint
            == "8db5fe6988f45d368a262ebf20da1e9e3878781bbe9687a8b9eacbbc18741868"
            && envelope.content_fingerprint
                == "44f0acb4e6490a90238d9fad2ae10557ee5879a7d556a681bd734c0dc602536c";
    }
    is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.241")
}
