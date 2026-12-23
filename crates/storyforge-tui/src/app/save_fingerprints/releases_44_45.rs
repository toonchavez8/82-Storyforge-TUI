//! Exact published fingerprints for this range of Academy releases.

use super::{SaveEnvelope, is_compatible_academy_release};

pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version == "1.4-storyforge.45" {
        if previous_version == "1.4-storyforge.44" {
            return envelope.ruleset_fingerprint
                == "f64d89a95f90d28b78deb7781b44498672da1315d2be6cf6b19c83803c7c2593"
                && envelope.content_fingerprint
                    == "4b9a97e3c394441060e96c7f4ec5791db7b25171fc1c90ffeabeb00d48837940";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.44");
    }
    if current_version == "1.4-storyforge.44" {
        if previous_version == "1.4-storyforge.43" {
            return envelope.ruleset_fingerprint
                == "e0cb4cd0a832379db8e1c10fa9eb236d66a936de2f1ba5278d668cf454877e65"
                && envelope.content_fingerprint
                    == "4c7381b3e03979d366bf46355571ea51dd7ff9e8bad41c5cfeb43b4c0a7916c7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.43");
    }
    // Match published campaign and ruleset fingerprints before upgrading a save.
    false
}
