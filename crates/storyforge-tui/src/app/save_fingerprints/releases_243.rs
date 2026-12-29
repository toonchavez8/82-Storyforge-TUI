//! Exact published fingerprints for the Academy release that adds Draught indifference.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version != "1.4-storyforge.243" {
        return false;
    }
    if previous_version == "1.4-storyforge.242" {
        return envelope.ruleset_fingerprint
            == "ff4c411c86f1c130e73552341377c58b5fa72afb5b84c7fdb91b93ac5f68cc86"
            && envelope.content_fingerprint
                == "dd4637dab1547f24ef62b18da0f3da3ec79d8daf3836076e337c91ee3375732f";
    }
    is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.242")
}
