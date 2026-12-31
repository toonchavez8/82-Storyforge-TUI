//! Exact fingerprint gate for the Academy multi-opponent area spell release.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version != "1.4-storyforge.245" {
        return false;
    }
    if previous_version == "1.4-storyforge.244" {
        return envelope.ruleset_fingerprint
            == "a4ea81b238439f256d5370229932dcc5c9d352ce1c9b160d2f0925f98c8ea522"
            && envelope.content_fingerprint
                == "405e6a22b005abc2d1a43078d2f2b5d4a865a08c201bcb61d22b39620bc3bf6a";
    }
    is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.244")
}
