//! Exact fingerprint gate for the Academy Aguamenti release.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version != "1.4-storyforge.247" {
        return false;
    }
    if previous_version == "1.4-storyforge.246" {
        return envelope.ruleset_fingerprint
            == "4e2136767be383a4deacd54f17899121ea43594e9ec640cc99aead529c08d82b"
            && envelope.content_fingerprint
                == "890cf782d70ecea89ae53bf6f6618120082b371d1691be652b20526bdbaf2303";
    }
    is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.246")
}
