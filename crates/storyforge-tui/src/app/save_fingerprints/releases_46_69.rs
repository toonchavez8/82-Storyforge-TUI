//! Exact published fingerprints for this range of Academy releases.

use super::{SaveEnvelope, is_compatible_academy_release};

#[expect(
    clippy::too_many_lines,
    reason = "published fingerprint pairs are kept together for auditability"
)]
pub(super) fn matches(
    envelope: &SaveEnvelope,
    previous_version: &str,
    current_version: &str,
) -> bool {
    if current_version == "1.4-storyforge.69" {
        if previous_version == "1.4-storyforge.68" {
            return envelope.ruleset_fingerprint
                == "7b8b4c627e773b1d372a9773f9fa1feded9c250b1e1562cbeb190a74bc8740fe"
                && envelope.content_fingerprint
                    == "6c1c3abcf7c09094abaa197eaf6f17d26f0264d471ce4ca0f359217e34cee17a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.68");
    }
    if current_version == "1.4-storyforge.68" {
        if previous_version == "1.4-storyforge.67" {
            return envelope.ruleset_fingerprint
                == "9475594ec4ef7069ef49eacea41d8d6500a357ccf83cf97c025bf07f8808fe9c"
                && envelope.content_fingerprint
                    == "50137964d0a8bd3bdee7a019221c5b48e131bde58199a7495e90d234f9d26358";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.67");
    }
    if current_version == "1.4-storyforge.67" {
        if previous_version == "1.4-storyforge.66" {
            return envelope.ruleset_fingerprint
                == "ba24e888f582d09e01708e36bfe9f23221927eafb7f4291b54b456658b2fc011"
                && envelope.content_fingerprint
                    == "79f3d61b8e4efb9da7141fab9ff925cffc101486d57ea37b260c533d301e9d72";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.66");
    }
    if current_version == "1.4-storyforge.66" {
        if previous_version == "1.4-storyforge.65" {
            return envelope.ruleset_fingerprint
                == "efa71f52c07ba3f13de4be417f07099b7b1ac42345ce446cbffbabcdf8f929ec"
                && envelope.content_fingerprint
                    == "8c068a0d67f6bdb64fa0e0b2726470e99c7cc7b3d41de2691c16da9bfb3eb36a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.65");
    }
    if current_version == "1.4-storyforge.65" {
        if previous_version == "1.4-storyforge.64" {
            return envelope.ruleset_fingerprint
                == "6819f2ed3ac4e6de7d71d0a4fd43d9441486014b81c93bb7c80a4353e0515949"
                && envelope.content_fingerprint
                    == "b1bf281ebf5e4fe3cb9123613da94424cdcd68dcee82e6877628d8272a7d9da2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.64");
    }
    if current_version == "1.4-storyforge.64" {
        if previous_version == "1.4-storyforge.63" {
            return envelope.ruleset_fingerprint
                == "aa57b041f3f1c37929e9f37c649b3df5214f3ac9fcd506ac3ae366df869da38b"
                && envelope.content_fingerprint
                    == "22750a644b59e45391125dc01123748d652f5807c2a2a44d92556df536f81cf1";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.63");
    }
    if current_version == "1.4-storyforge.63" {
        if previous_version == "1.4-storyforge.62" {
            return envelope.ruleset_fingerprint
                == "025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf"
                && envelope.content_fingerprint
                    == "0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.62");
    }
    if current_version == "1.4-storyforge.62" {
        if previous_version == "1.4-storyforge.61" {
            return envelope.ruleset_fingerprint
                == "7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead"
                && envelope.content_fingerprint
                    == "63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.61");
    }
    if current_version == "1.4-storyforge.61" {
        if previous_version == "1.4-storyforge.60" {
            return envelope.ruleset_fingerprint
                == "9f456986b82e65c4ee1d0161437ce12309a8eb3fd06e187a7c6a2b8924cf6fa4"
                && envelope.content_fingerprint
                    == "9b82a196f3b1e0f9c10f658f52c394604d88265c2abec7b8b75fb36fc90f833b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.60");
    }
    if current_version == "1.4-storyforge.60" {
        if previous_version == "1.4-storyforge.59" {
            return envelope.ruleset_fingerprint
                == "89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5"
                && envelope.content_fingerprint
                    == "00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.59");
    }
    if current_version == "1.4-storyforge.59" {
        if previous_version == "1.4-storyforge.58" {
            return envelope.ruleset_fingerprint
                == "3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a"
                && envelope.content_fingerprint
                    == "4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.58");
    }
    if current_version == "1.4-storyforge.58" {
        if previous_version == "1.4-storyforge.57" {
            return envelope.ruleset_fingerprint
                == "cbb9185d64ad561f4fbdbb94d29fd4e43abecdceb3de0cd8e105899761001bab"
                && envelope.content_fingerprint
                    == "b12ef6c6a82cad8e68fbcc6c5c63c784217bdb55f0f1c65f3d93320e93582076";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.57");
    }
    if current_version == "1.4-storyforge.57" {
        if previous_version == "1.4-storyforge.56" {
            return envelope.ruleset_fingerprint
                == "3f6d4d6e8fc228678f959e4c6d8d4bb0621ddf0dad3efb3393345b0771a8e17c"
                && envelope.content_fingerprint
                    == "43e1cfd947c3621176f43fb394d992a507131681bfff9df5ac4041b60c4080c8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.56");
    }
    if current_version == "1.4-storyforge.56" {
        if previous_version == "1.4-storyforge.55" {
            return envelope.ruleset_fingerprint
                == "ddb15bb050aa79d38ff2476304365ecf080a1b4aa2e326d4817a78cd4c0369f2"
                && envelope.content_fingerprint
                    == "4ec676f73d5b08d05316518a2b554ec7341504fd0bc4c7a3088d13b630394be9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.55");
    }
    if current_version == "1.4-storyforge.55" {
        if previous_version == "1.4-storyforge.54" {
            return envelope.ruleset_fingerprint
                == "f19665e1e4dd8248bdcd271d0458a9aa8d73a13e28c4ea9dba9fdf7dd3394e66"
                && envelope.content_fingerprint
                    == "f99521d15163875b915f2f07b326610e98ba3a52373879a2b915864adc31b0c9";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.54");
    }
    if current_version == "1.4-storyforge.54" {
        if previous_version == "1.4-storyforge.53" {
            return envelope.ruleset_fingerprint
                == "2554b2b82e669bca4bbf05fb932133e42933c8d0985c6639febab5d2c7bc0f05"
                && envelope.content_fingerprint
                    == "22c27e0911d2f76d8551dc58e233c3135442da93f48c9d0f148de98e745dbc95";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.53");
    }
    if current_version == "1.4-storyforge.53" {
        if previous_version == "1.4-storyforge.52" {
            return envelope.ruleset_fingerprint
                == "e57c5470087b8bb341812ef94efea97abf295a96d7ab6aad1971d4475fb2ae4c"
                && envelope.content_fingerprint
                    == "1506bf6a95f68e262a14f4e7e72e5f4291b84b09f6153511a3bafe07f4e66e75";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.52");
    }
    if current_version == "1.4-storyforge.52" {
        if previous_version == "1.4-storyforge.51" {
            return envelope.ruleset_fingerprint
                == "8bab1e27b73d02262c68dd1f3444b06becdd56352670df52da9c2918e40a7b6a"
                && envelope.content_fingerprint
                    == "d1c5178b90e7d1f59f2e302a221f888d21c1d0ab3216304608d2e76a2ddf4f5a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.51");
    }
    if current_version == "1.4-storyforge.51" {
        if previous_version == "1.4-storyforge.50" {
            return envelope.ruleset_fingerprint
                == "632faae48fe45b854998c70349b4656696f64c315233f78502877e87705f682e"
                && envelope.content_fingerprint
                    == "4e91b2463667ffab2f37b64d1671c98611044aa2354d9115fed36029463fa94f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.50");
    }
    if current_version == "1.4-storyforge.50" {
        if previous_version == "1.4-storyforge.49" {
            return envelope.ruleset_fingerprint
                == "21a0fb4ae9acbc8a2e323c88f52a48da90dcaeb1daefc1a18ee016347ecefa44"
                && envelope.content_fingerprint
                    == "cbcceef130dc65268dfa559bc90486d784272e40b2b678b7b2c107a276658e80";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.49");
    }
    if current_version == "1.4-storyforge.49" {
        if previous_version == "1.4-storyforge.48" {
            return envelope.ruleset_fingerprint
                == "c0f90d6728d60225d7ba3b7f411cdf566b401554587e52616a94c30c83e3929e"
                && envelope.content_fingerprint
                    == "7c862f80082d68f1595079332b9bd8f75225b5f52251e9c062d83e491bbaa78c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.48");
    }
    if current_version == "1.4-storyforge.48" {
        if previous_version == "1.4-storyforge.47" {
            return envelope.ruleset_fingerprint
                == "5807fc671ab51ffb7b027b5e0714b8081bff718393e92dada936b4c17e56d8cf"
                && envelope.content_fingerprint
                    == "9a4e178668596efa39cf40ea95564a1e4f6d51fd616b8f3ec8c036f66bbce6d4";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.47");
    }
    if current_version == "1.4-storyforge.47" {
        if previous_version == "1.4-storyforge.46" {
            return envelope.ruleset_fingerprint
                == "0ed9bea0443da8026662ed543d60cd56f9312be4d9f82056ee7f0a109b5b64fc"
                && envelope.content_fingerprint
                    == "cd4937ea27fb38fb0ea85a83eb9edc286193803f23adf77a211aa40fc933613a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.46");
    }
    if current_version == "1.4-storyforge.46" {
        if previous_version == "1.4-storyforge.45" {
            return envelope.ruleset_fingerprint
                == "82bf0fca076fc4f8cd64d05de7c4278d0b15e810a2a62df01199992f0312e9e1"
                && envelope.content_fingerprint
                    == "bad2043bf88f1818a5030f925e6cced44631e2e3fb3867e2164feb295d8aba1b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.45");
    }
    false
}
