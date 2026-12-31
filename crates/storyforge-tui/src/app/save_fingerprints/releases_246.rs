//! Exact fingerprint gate for the Academy visible-target spell release.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version != "1.4-storyforge.246" {
        return false;
    }
    if previous_version == "1.4-storyforge.245" {
        return envelope.ruleset_fingerprint
            == "44b12a8e0068db43368dff816b979a39c4fc7736a055822d58ab231fe80cdf35"
            && envelope.content_fingerprint
                == "aa8a45b3973b587e4ba8fb13bd3b973641ad82f0f2246c4063985c97c6dbf376";
    }
    is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.245")
}
