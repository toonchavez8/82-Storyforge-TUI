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
    if current_version == "1.4-storyforge.93" {
        if previous_version == "1.4-storyforge.92" {
            return envelope.ruleset_fingerprint
                == "c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f"
                && envelope.content_fingerprint
                    == "bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.92");
    }
    if current_version == "1.4-storyforge.92" {
        if previous_version == "1.4-storyforge.91" {
            return envelope.ruleset_fingerprint
                == "09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732"
                && envelope.content_fingerprint
                    == "974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.91");
    }
    if current_version == "1.4-storyforge.91" {
        if previous_version == "1.4-storyforge.90" {
            return envelope.ruleset_fingerprint
                == "c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326"
                && envelope.content_fingerprint
                    == "628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.90");
    }
    if current_version == "1.4-storyforge.90" {
        if previous_version == "1.4-storyforge.89" {
            return envelope.ruleset_fingerprint
                == "708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9"
                && envelope.content_fingerprint
                    == "9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.89");
    }
    if current_version == "1.4-storyforge.88" {
        if previous_version == "1.4-storyforge.87" {
            return envelope.ruleset_fingerprint
                == "dcb576f7ccd6e27c499059fb9c83434bb14db0138c4635c00fb3824c8c106671"
                && envelope.content_fingerprint
                    == "cfe250a73eb3704adb59ce5be5e7344ff61cbabe9a088eeb4bcab9f14f288eb8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.87");
    }
    if current_version == "1.4-storyforge.89" {
        if previous_version == "1.4-storyforge.88" {
            return envelope.ruleset_fingerprint
                == "d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a"
                && envelope.content_fingerprint
                    == "af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.88");
    }
    if current_version == "1.4-storyforge.85" {
        if previous_version == "1.4-storyforge.84" {
            return envelope.ruleset_fingerprint
                == "da3760e734f25807a6dad2bc2a56c1849786ee8e65d7dfa3d61dc320fa9eaa32"
                && envelope.content_fingerprint
                    == "12ff286b6ac265d2c4ad4f2ef584de472b40d4b00c540dcb0df39004e34ce978";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.84");
    }
    if current_version == "1.4-storyforge.87" {
        if previous_version == "1.4-storyforge.86" {
            return envelope.ruleset_fingerprint
                == "367b708b89673ff652b626b389cee6d6f40e5fc4239daffc3985824a727d5159"
                && envelope.content_fingerprint
                    == "6d006d76935af06980f55b257a059058e1709fc6c934c090e30c9ac3a3307d5c";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.86");
    }
    if current_version == "1.4-storyforge.86" {
        if previous_version == "1.4-storyforge.85" {
            return envelope.ruleset_fingerprint
                == "40a7630fbbd1d17e729b410c1a413ba396932b950e7e0f9c803809266be112"
                && envelope.content_fingerprint
                    == "d1c27815cac515efd200e4974d797e48d8fa9f407067f536ca043abde8ae0c93";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.85");
    }
    if current_version == "1.4-storyforge.84" {
        if previous_version == "1.4-storyforge.83" {
            return envelope.ruleset_fingerprint
                == "a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d"
                && envelope.content_fingerprint
                    == "3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.83");
    }
    if current_version == "1.4-storyforge.83" {
        if previous_version == "1.4-storyforge.82" {
            return envelope.ruleset_fingerprint
                == "aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f"
                && envelope.content_fingerprint
                    == "c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.82");
    }
    if current_version == "1.4-storyforge.82" {
        if previous_version == "1.4-storyforge.81" {
            return envelope.ruleset_fingerprint
                == "7e3adfda55f41a64478539f566d5048c307ec50ce78b39fc9019ebd6643f677e"
                && envelope.content_fingerprint
                    == "6425a0c0c84c6fef968f107184f41287d956044adb3fe313c7f6ae2d51bb8b99";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.81");
    }
    if current_version == "1.4-storyforge.81" {
        if previous_version == "1.4-storyforge.80" {
            return envelope.ruleset_fingerprint
                == "e45bd92b1ae25d25687f5fffd66aacac66798343a0d964fd4785457d27f1f283"
                && envelope.content_fingerprint
                    == "6564ed3b6856486719ccf29f5b1ae015b8ef5fd8b87e90559a500f31977362f";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.80");
    }
    if current_version == "1.4-storyforge.80" {
        if previous_version == "1.4-storyforge.79" {
            return envelope.ruleset_fingerprint
                == "4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51"
                && envelope.content_fingerprint
                    == "d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.79");
    }
    if current_version == "1.4-storyforge.79" {
        if previous_version == "1.4-storyforge.78" {
            return envelope.ruleset_fingerprint
                == "7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b"
                && envelope.content_fingerprint
                    == "14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.78");
    }
    if current_version == "1.4-storyforge.78" {
        if previous_version == "1.4-storyforge.77" {
            return envelope.ruleset_fingerprint
                == "9efd18c97c0963982c09730cf42bbb3272d9ed925b89ef7d56120bac757c8162"
                && envelope.content_fingerprint
                    == "7b62f2666e8444720582ec06c894ef6dc173424f3cdfdb0d40ee7712816d98c7";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.77");
    }
    if current_version == "1.4-storyforge.77" {
        if previous_version == "1.4-storyforge.76" {
            return envelope.ruleset_fingerprint
                == "ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929"
                && envelope.content_fingerprint
                    == "c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.76");
    }
    if current_version == "1.4-storyforge.76" {
        if previous_version == "1.4-storyforge.75" {
            return envelope.ruleset_fingerprint
                == "f61bd429865ef3191c98b045a8ff6b58d4316e30b8434c6857d7eba3b30c77c6"
                && envelope.content_fingerprint
                    == "f0a0e808e302bb55ca5afc88627aa225adbe1952da7c53411bf1656a3d5e1932";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.75");
    }
    if current_version == "1.4-storyforge.75" {
        if previous_version == "1.4-storyforge.74" {
            let ruleset_matches = envelope.ruleset_fingerprint
                == "4f1d330cfc9dba535b6ef8ebd460ce87ec8c556d7b00b953aa667e2aafa1e36a";
            let content_matches = envelope.content_fingerprint
                == "6855257b765c58e8bc808d984dd3db91c0fecfdd281e21f950cb2eac747f14fe";
            return ruleset_matches && content_matches;
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.74");
    }
    if current_version == "1.4-storyforge.74" {
        if previous_version == "1.4-storyforge.73" {
            return envelope.ruleset_fingerprint
                == "b881f19f85a84f32619c53f0d949bc9a9259b839a42c4f335dec3f407c3f435a"
                && envelope.content_fingerprint
                    == "b7bc31f39b3f873973a9702a2e06d4c5fd797c19d72c226f3ab91bca0a041af8";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.73");
    }
    if current_version == "1.4-storyforge.73" {
        if previous_version == "1.4-storyforge.72" {
            return envelope.ruleset_fingerprint
                == "45e561dbdeb07754c9d2bdac4b02d5ed8f88424f82d3e68f63402a4be7979e58"
                && envelope.content_fingerprint
                    == "10e8d0761f860187b5a06d852b41cf64e8a0be09196ddf53b5cd7c3976d5dd7b";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.72");
    }
    if current_version == "1.4-storyforge.72" {
        if previous_version == "1.4-storyforge.71" {
            return envelope.ruleset_fingerprint
                == "c5efbdfeb356f3b8c6d6403d0ca3919ecb2fcf369107cd5ad4aee72b480157a0"
                && envelope.content_fingerprint
                    == "5bae3abbffb739b27558a7c84c37eb9feb37ceb2ffeb3751b89af6370f3ba42a";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.71");
    }
    if current_version == "1.4-storyforge.71" {
        if previous_version == "1.4-storyforge.70" {
            return envelope.ruleset_fingerprint
                == "deb37293a43ace3831f9af4dd1d73b96bf1d46d7452732bb3651806498c7a7f9"
                && envelope.content_fingerprint
                    == "88e6deb70d8cf7031e0bb7e99ec342013588defd547857d414b4d4aef9194a2d";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.70");
    }
    if current_version == "1.4-storyforge.70" {
        if previous_version == "1.4-storyforge.69" {
            return envelope.ruleset_fingerprint
                == "f9c104039d9b80b78797a518f4aef62674c1c7d27a1ef09284e845a6f5118d83"
                && envelope.content_fingerprint
                    == "8af6e130ce74f92f9f75289ab7113804044af118e445691b1e176c7ff14ca5b0";
        }
        return is_compatible_academy_release(envelope, previous_version, "1.4-storyforge.69");
    }
    false
}
