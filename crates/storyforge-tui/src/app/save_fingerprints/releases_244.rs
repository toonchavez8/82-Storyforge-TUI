//! Exact fingerprint gate for the Academy release that adds Protego Totalum.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version != "1.4-storyforge.244" {
        return false;
    }
    if previous_version == "1.4-storyforge.243" {
        return envelope.ruleset_fingerprint
            == "9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba"
            && envelope.content_fingerprint
                == "96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16";
    }
    is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.243")
}
